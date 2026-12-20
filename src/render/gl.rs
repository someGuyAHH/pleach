//! The OpenGL 3.3 renderer.
//!
//! Every shape is one instance of the same quad, and one fragment shader draws all kinds. A frame
//! is usually a single draw call; only switching between application images starts another.

use std::{
    collections::HashMap,
    ffi::{CStr, c_void},
    ops::Range,
    rc::Weak,
};

use bytemuck::{Pod, Zeroable};
use cosmic_text::{CacheKey, SwashCache, SwashContent};
use glow::HasContext;

use crate::{
    draw::{DrawList, Icon, Shape, Texture, TextureData},
    geom::{Color, Rect, Sides, Vec2},
    render::{
        atlas::Shelves,
        shaders::Shaders,
        views::{GlLoader, Views},
    },
    shader::{Material, Shader},
    text::TextSystem,
    widget::NodeId,
};

pub(super) const VERTEX: &str = r#"#version 330 core
layout(location = 0) in vec4 a_rect;
layout(location = 1) in vec4 a_aux;
layout(location = 2) in vec4 a_radii;
layout(location = 3) in vec4 a_params;
layout(location = 4) in vec4 a_clip;
layout(location = 5) in vec4 a_fill;
layout(location = 6) in vec4 a_border;
layout(location = 7) in vec4 a_fill2;
uniform vec2 u_size;
out vec2 v_pos;
out vec2 v_uv;
flat out vec4 v_rect, v_aux, v_radii, v_params, v_clip, v_fill, v_border, v_fill2;

void main() {
    vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    int kind = int(a_params.z);
    // Room for soft edges. Glyphs and images cover their rectangle exactly.
    float pad = kind == 2 || kind == 3 || kind == 5 || kind == 6 ? 0.0 : 1.0 + a_params.y * 1.5;
    v_pos = a_rect.xy - pad + corner * (a_rect.zw + 2.0 * pad);
    v_uv = mix(a_aux.xy, a_aux.zw, corner);
    v_rect = a_rect; v_aux = a_aux; v_radii = a_radii; v_params = a_params;
    v_clip = a_clip; v_fill = a_fill; v_border = a_border; v_fill2 = a_fill2;
    gl_Position = vec4((v_pos / u_size * 2.0 - 1.0) * vec2(1.0, -1.0), 0.0, 1.0);
}
"#;

/// What Pleach's own fragment shader and those of applications have in common.
pub(super) const COMMON: &str = r#"#version 330 core
in vec2 v_pos;
in vec2 v_uv;
flat in vec4 v_rect, v_aux, v_radii, v_params, v_clip, v_fill, v_border, v_fill2;
uniform sampler2D u_image;
out vec4 color;

void pl_clip() {
    if (any(lessThan(v_pos, v_clip.xy)) || any(greaterThanEqual(v_pos, v_clip.zw))) discard;
}

vec4 pl_premul(vec4 c) { return vec4(c.rgb * c.a, c.a); }

// Signed distance to a rounded box. Radii run clockwise from the top left.
float pl_box(vec2 p, vec2 half_size, vec4 radii) {
    vec2 side = p.x < 0.0 ? radii.xw : radii.yz;
    float r = min(p.y < 0.0 ? side.x : side.y, min(half_size.x, half_size.y));
    vec2 q = abs(p) - half_size + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

// Puts the border over the colour of a box. `d` is the distance to its outline.
vec4 pl_border(vec4 c, float d, vec2 p, vec2 half_size) {
    if (v_params.w > 0.0) {
        // Sides differ. One without a border moves out of the way, or its soft edge would show it.
        vec4 w = mix(v_aux, vec4(-1.0), equal(v_aux, vec4(0.0)));
        vec4 r = max(v_radii - max(w.xzzx, w.yyww), 0.0) * vec4(greaterThan(v_radii, vec4(0.0)));
        float inner = pl_box(p - (w.xy - w.zw) * 0.5, half_size - (w.xy + w.zw) * 0.5, r);
        return mix(c, pl_premul(v_border), clamp(inner + 0.5, 0.0, 1.0));
    }
    if (v_params.x > 0.0) return mix(c, pl_premul(v_border), clamp(d + v_params.x + 0.5, 0.0, 1.0));
    return c;
}
"#;

const FRAGMENT: &str = r#"
uniform sampler2D u_atlas;

// Letters match the screen pixel for pixel, unless they are scaled.
vec4 letter() {
    if (v_params.w > 0.0) return texture(u_atlas, v_uv);
    return texelFetch(u_atlas, ivec2(v_uv * vec2(textureSize(u_atlas, 0))), 0);
}

void main() {
    pl_clip();
    vec2 half_size = v_rect.zw * 0.5;
    vec2 p = v_pos - v_rect.xy - half_size;
    int kind = int(v_params.z);
    if (kind == 0) {
        float d = pl_box(p, half_size, v_radii);
        vec4 c = pl_premul(v_fill);
        if (v_fill2 != v_fill) c = mix(c, pl_premul(v_fill2), clamp(p.y / v_rect.w + 0.5, 0.0, 1.0));
        color = pl_border(c, d, p, half_size) * clamp(0.5 - d, 0.0, 1.0);
    } else if (kind == 1) {
        float d = pl_box(p, half_size, v_radii);
        float t = 1.0 - smoothstep(-v_params.y, v_params.y * 1.5, d);
        color = pl_premul(v_fill) * t * t;
    } else if (kind == 2) {
        color = pl_premul(v_fill) * letter().a;
    } else if (kind == 3) {
        color = pl_premul(letter()) * v_fill.a;
    } else if (kind == 4) {
        vec2 a = v_pos - v_aux.xy, b = v_aux.zw - v_aux.xy;
        float h = clamp(dot(a, b) / max(dot(b, b), 1e-6), 0.0, 1.0);
        color = pl_premul(v_fill) * clamp(0.5 + v_params.x * 0.5 - length(a - b * h), 0.0, 1.0);
    } else if (kind == 5) {
        color = pl_premul(texture(u_image, v_uv)) * v_fill.a;
        if (v_radii != vec4(0.0)) color *= clamp(0.5 - pl_box(p, half_size, v_radii), 0.0, 1.0);
    } else {
        color = vec4(texture(u_image, v_uv).rgb, 1.0) * v_fill.a;
    }
}
"#;

/// Quads that are drawn in one go.
struct Batch {
    image: Option<u64>,
    material: Option<Material>,
    range: Range<usize>,
}

#[derive(Clone, Copy)]
enum Kind {
    Box = 0,
    Shadow = 1,
    Glyph = 2,
    ColorGlyph = 3,
    Line = 4,
    Image = 5,
    /// Like an image, but opaque whatever its alpha says.
    View = 6,
}

/// One quad, in physical pixels.
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Quad {
    rect: [f32; 4],
    /// Texture coordinates, the two ends of a line, or borders that differ.
    aux: [f32; 4],
    radii: [f32; 4],
    /// Border or line width, blur (or the opacity of a box with a material), kind, and 1.0 for letters that need smoothing or borders that differ.
    params: [f32; 4],
    /// Left, top, right, bottom.
    clip: [f32; 4],
    fill: [u8; 4],
    border: [u8; 4],
    /// The colour of a box at its bottom.
    fill2: [u8; 4],
}

/// Where a glyph sits in the atlas, and how to position it.
#[derive(Clone, Copy)]
struct Glyph {
    uv: [f32; 4],
    offset: (i32, i32),
    size: (u32, u32),
    color: bool,
}

struct Image {
    texture: glow::Texture,
    /// Whether it has smaller copies of itself, for drawing it much smaller than it is.
    mipmaps: bool,
    owner: Weak<TextureData>,
}

/// Draws with an OpenGL 3.3 context that you provide and keep current.
pub struct GlRenderer {
    gl: glow::Context,
    program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    u_size: Option<glow::UniformLocation>,

    atlas: glow::Texture,
    atlas_size: u32,
    shelves: Shelves,
    glyphs: HashMap<CacheKey, Option<Glyph>>,
    /// Where icons sit in the atlas, by path, the area it is drawn in, and size in pixels.
    icons: HashMap<(&'static str, u32, u32), [f32; 4]>,
    swash: SwashCache,
    fonts: u64,
    /// Set when the atlas filled up in the middle of a frame.
    overflow: bool,

    images: HashMap<u64, Image>,
    views: Views,
    shaders: Shaders,
    quads: Vec<Quad>,
}

fn bytes(c: Color) -> [u8; 4] {
    [c.r, c.g, c.b, c.a]
}

/// Left, top, right and bottom in whole physical pixels.
pub(super) fn edges(r: Rect, s: f32) -> [f32; 4] {
    [r.x * s, r.y * s, r.right() * s, r.bottom() * s].map(f32::round)
}

impl GlRenderer {
    /// Cannot show any [`GlView`](crate::GlView). Use [`GlRenderer::from_loader`] for that.
    ///
    /// # Safety
    ///
    /// The context must be current on this thread now and whenever the renderer is used or dropped.
    pub unsafe fn new(gl: glow::Context) -> crate::Result<Self> {
        unsafe { Self::with(gl, None) }
    }

    /// Gets its OpenGL functions, and those of every [`GlView`](crate::GlView), from `find`.
    ///
    /// # Safety
    ///
    /// The same as for [`GlRenderer::new`], and `find` must return functions of that context.
    pub unsafe fn from_loader(find: impl Fn(&CStr) -> *const c_void + 'static) -> crate::Result<Self> {
        unsafe {
            let gl = glow::Context::from_loader_function_cstr(&find);
            Self::with(gl, Some(GlLoader::new(find)))
        }
    }

    unsafe fn with(gl: glow::Context, loader: Option<GlLoader>) -> crate::Result<Self> {
        unsafe {
            let program = link(&gl, VERTEX, &[COMMON, FRAGMENT].concat())?;
            gl.use_program(Some(program));

            let (vao, vbo) = (gl.create_vertex_array()?, gl.create_buffer()?);
            gl.bind_vertex_array(Some(vao));
            for i in 0..8 {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_divisor(i, 1);
            }
            let u_size = gl.get_uniform_location(program, "u_size");
            let atlas_size = 1024;
            let atlas = new_texture(&gl, atlas_size, atlas_size, None, glow::LINEAR)?;
            Ok(GlRenderer {
                program,
                vao,
                vbo,
                u_size,
                atlas,
                atlas_size,
                shelves: Shelves::new(atlas_size),
                glyphs: HashMap::new(),
                icons: HashMap::new(),
                swash: SwashCache::new(),
                fonts: 0,
                overflow: false,
                images: HashMap::new(),
                views: Views::new(loader),
                shaders: Shaders::default(),
                quads: Vec::new(),
                gl,
            })
        }
    }

    pub fn gl(&self) -> &glow::Context {
        &self.gl
    }

    /// Draws a frame into the current framebuffer, `size` physical pixels large.
    pub fn render(&mut self, list: &DrawList, text: &mut TextSystem, size: (u32, u32), scale: f32) {
        if self.fonts != text.generation {
            self.fonts = text.generation;
            self.clear_glyphs(self.atlas_size);
        }
        let mut batches = self.build(list, text, scale);
        // Starting over with an empty or larger atlas makes room for this frame's glyphs.
        let limit = unsafe { self.gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) }.clamp(1024, 8192) as u32;
        while self.overflow && self.atlas_size < limit {
            self.clear_glyphs((self.atlas_size * 2).min(limit));
            batches = self.build(list, text, scale);
        }
        // Glyphs that still do not fit stay invisible for this frame.
        if self.overflow {
            self.clear_glyphs(self.atlas_size);
        }
        unsafe {
            self.views.update(&self.gl, list, scale);
            self.draw(&batches, size, scale, list.time);
            self.shaders.clean_up(&self.gl, false);
        }
        let gl = &self.gl;
        self.images.retain(|_, i| {
            let used = i.owner.strong_count() > 0;
            if !used {
                unsafe { gl.delete_texture(i.texture) };
            }
            used
        });
        self.clean_up_views();
    }

    /// Gives removed views the chance to clean up, also when there is no frame to draw.
    pub(crate) fn clean_up_views(&mut self) {
        unsafe { self.views.clean_up(&self.gl, false) };
    }

    /// To be called once the last frame is on the screen.
    pub(crate) fn presented(&mut self) {
        unsafe { self.views.presented(&self.gl) };
    }

    /// The views that could not be set up, and why.
    pub(crate) fn take_failures(&mut self) -> Vec<(NodeId, String)> {
        self.views.take_failures()
    }

    /// The shaders with mistakes, and what those are.
    pub(crate) fn take_shader_failures(&mut self) -> Vec<(Shader, String)> {
        self.shaders.take_failures()
    }

    unsafe fn draw(&self, batches: &[Batch], size: (u32, u32), scale: f32, time: f32) {
        let gl = &self.gl;
        unsafe {
            gl.viewport(0, 0, size.0 as i32, size.1 as i32);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::FRAMEBUFFER_SRGB);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.use_program(Some(self.program));
            gl.uniform_2_f32(self.u_size.as_ref(), size.0 as f32, size.1 as f32);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.atlas));
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(&self.quads), glow::STREAM_DRAW);
            gl.active_texture(glow::TEXTURE1);
            let mut own = true;
            for Batch { image, material, range } in batches {
                let bound = material.as_ref().is_some_and(|m| self.shaders.bind(gl, m, size, scale, time));
                if !bound && !own {
                    gl.use_program(Some(self.program));
                }
                own = !bound;
                let find = |id| self.images.get(&id).map(|i| i.texture).or_else(|| self.views.texture(id));
                let texture = image.and_then(find);
                gl.bind_texture(glow::TEXTURE_2D, texture);
                // OpenGL 3.3 cannot start at an instance, so the attributes move instead.
                let stride = size_of::<Quad>();
                let base = range.start * stride;
                for i in 0..5 {
                    gl.vertex_attrib_pointer_f32(
                        i as u32,
                        4,
                        glow::FLOAT,
                        false,
                        stride as i32,
                        (base + i * 16) as i32,
                    );
                }
                for i in 0..3 {
                    let at = (base + 80 + i * 4) as i32;
                    gl.vertex_attrib_pointer_f32(5 + i as u32, 4, glow::UNSIGNED_BYTE, true, stride as i32, at);
                }
                gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, range.len() as i32);
            }
            gl.active_texture(glow::TEXTURE0);
            gl.bind_vertex_array(None);
        }
    }

    /// Fills `quads` and splits them wherever the bound image changes.
    fn build(&mut self, list: &DrawList, text: &mut TextSystem, s: f32) -> Vec<Batch> {
        self.quads.clear();
        self.overflow = false;
        let mut batches = vec![Batch { image: None, material: None, range: 0..0 }];
        for item in &list.items {
            let material = match &item.shape {
                Shape::Box { material, .. } | Shape::Image { material, .. } => material.as_ref(),
                _ => None,
            };
            let material = material.filter(|m| unsafe { self.shaders.prepare(&self.gl, &m.shader) });
            self.use_material(&mut batches, material);
            let clip = edges(item.clip, s);
            let quad = |kind: Kind, rect: Rect, fill: Color| Quad {
                rect: [rect.x * s, rect.y * s, rect.w * s, rect.h * s],
                params: [0.0, 0.0, kind as u32 as f32, 0.0],
                clip,
                fill: bytes(fill),
                ..Quad::default()
            };
            match &item.shape {
                Shape::Box { rect, radii, fill, gradient, border, border_width, alpha, .. } => {
                    // A shader gets the plain colours, and fades what it makes of them.
                    let shown = |c: Color| if material.is_some() { c } else { c.fade(*alpha) };
                    let mut q = quad(Kind::Box, *rect, shown(*fill));
                    q.radii = radii.map(|r| r * s);
                    let w = border_width.map(|w| (w * s).round());
                    if w == Sides::all(w.left) {
                        q.params[0] = w.left;
                    } else {
                        (q.aux, q.params[3]) = ([w.left, w.top, w.right, w.bottom], 1.0);
                    }
                    q.fill2 = bytes(shown(gradient.unwrap_or(*fill)));
                    q.border = bytes(border.fade(*alpha));
                    if material.is_some() {
                        q.params[1] = *alpha;
                    }
                    self.quads.push(q);
                }
                Shape::Shadow { rect, radii, blur, color } => {
                    let mut q = quad(Kind::Shadow, *rect, *color);
                    q.radii = radii.map(|r| r * s);
                    q.params[1] = blur * s;
                    self.quads.push(q);
                }
                Shape::Line { from, to, width, color } => {
                    let half = width / 2.0;
                    let (a, b) = (from.min(*to), from.max(*to));
                    let rect = Rect::new(a.x - half, a.y - half, b.x - a.x + width, b.y - a.y + width);
                    let mut q = quad(Kind::Line, rect, *color);
                    q.aux = [from.x * s, from.y * s, to.x * s, to.y * s];
                    q.params[0] = width * s;
                    self.quads.push(q);
                }
                Shape::Image { rect, texture, uv, radii, alpha, .. } => {
                    self.upload(texture);
                    let (size, seen) = (rect.size() * s, texture.size());
                    if size.x < uv.w * seen.x * 0.5 || size.y < uv.h * seen.y * 0.5 {
                        self.add_mipmaps(texture);
                    }
                    self.use_texture(&mut batches, texture.0.id);
                    let mut q = quad(Kind::Image, *rect, Color::WHITE.fade(*alpha));
                    q.aux = [uv.x, uv.y, uv.right(), uv.bottom()];
                    q.radii = radii.map(|r| r * s);
                    self.quads.push(q);
                }
                Shape::View { rect, surface, alpha, .. } => {
                    self.use_texture(&mut batches, surface.0.id);
                    let mut q = quad(Kind::View, *rect, Color::WHITE.fade(*alpha));
                    // OpenGL puts the first row at the bottom.
                    q.aux = [0.0, 1.0, 1.0, 0.0];
                    self.quads.push(q);
                }
                Shape::Icon { rect, icon, color, scale } => {
                    // Drawn at its usual size and then stretched, like letters.
                    let size = (rect.w / scale * s).round() as u32;
                    let Some(uv) = self.icon(*icon, size) else { continue };
                    let mut q = quad(Kind::Glyph, *rect, *color);
                    if *scale == 1.0 {
                        q.rect = [(rect.x * s).round(), (rect.y * s).round(), size as f32, size as f32];
                    } else {
                        q.params[3] = 1.0;
                    }
                    q.aux = uv;
                    self.quads.push(q);
                }
                Shape::Text { layout, pos, color, scale } => {
                    // Scaled letters are placed as usual first, and then stretched as a whole.
                    let (k, scaled) = (*scale, *scale != 1.0);
                    let base = if scaled { Vec2::ZERO } else { *pos };
                    for run in layout.buffer.layout_runs() {
                        let top = pos.y + run.line_top * k;
                        let bottom = top + run.line_height * k;
                        if bottom < item.clip.y || top > item.clip.bottom() {
                            continue;
                        }
                        let origin = Vec2::new(base.x * s, ((base.y + run.line_y) * s).round());
                        for g in run.glyphs.iter().filter(|g| !layout.waiting || g.glyph_id != 0) {
                            let g = g.physical((origin.x, origin.y), s);
                            let Some(glyph) = self.glyph(text, g.cache_key) else { continue };
                            let (x, y) = (g.x + glyph.offset.0, g.y - glyph.offset.1);
                            let kind = if glyph.color { Kind::ColorGlyph } else { Kind::Glyph };
                            let mut rect = [x as f32, y as f32, glyph.size.0 as f32, glyph.size.1 as f32];
                            if scaled {
                                let at = [pos.x * s, pos.y * s, 0.0, 0.0];
                                rect = std::array::from_fn(|i| at[i] + rect[i] * k);
                            }
                            self.quads.push(Quad {
                                rect,
                                aux: glyph.uv,
                                params: [0.0, 0.0, kind as u32 as f32, f32::from(scaled)],
                                clip,
                                fill: bytes(*color),
                                ..Quad::default()
                            });
                        }
                    }
                }
            }
        }
        batches.last_mut().expect("starts with one").range.end = self.quads.len();
        batches
    }

    /// Starts another batch if the current one has a different material.
    fn use_material(&self, batches: &mut Vec<Batch>, material: Option<&Material>) {
        let last = batches.last_mut().expect("starts with one");
        if last.material.as_ref() != material {
            let at = self.quads.len();
            last.range.end = at;
            batches.push(Batch { image: None, material: material.cloned(), range: at..at });
        }
    }

    /// Starts another batch if the current one already uses a different texture.
    fn use_texture(&self, batches: &mut Vec<Batch>, id: u64) {
        let last = batches.last_mut().expect("starts with one");
        if last.image.is_some_and(|i| i != id) {
            let (at, material) = (self.quads.len(), last.material.clone());
            last.range.end = at;
            batches.push(Batch { image: None, material, range: at..at });
        }
        batches.last_mut().expect("just pushed").image = Some(id);
    }

    fn glyph(&mut self, text: &mut TextSystem, key: CacheKey) -> Option<Glyph> {
        if let Some(g) = self.glyphs.get(&key) {
            return *g;
        }
        let image = self.swash.get_image_uncached(&mut text.fonts, key);
        let glyph = image.filter(|i| i.placement.width > 0 && i.placement.height > 0).and_then(|i| {
            let (w, h) = (i.placement.width, i.placement.height);
            let rgba: Vec<u8> = match i.content {
                SwashContent::Mask => i.data.iter().flat_map(|a| [255, 255, 255, *a]).collect(),
                SwashContent::Color => i.data,
                SwashContent::SubpixelMask => {
                    i.data.as_chunks::<4>().0.iter().flat_map(|c| [255, 255, 255, c[1]]).collect()
                }
            };
            Some(Glyph {
                uv: self.pack(w, h, &rgba)?,
                offset: (i.placement.left, i.placement.top),
                size: (w, h),
                color: matches!(i.content, SwashContent::Color),
            })
        });
        if !self.overflow {
            self.glyphs.insert(key, glyph);
        }
        glyph
    }

    fn icon(&mut self, icon: Icon, size: u32) -> Option<[f32; 4]> {
        let key = (icon.path, icon.view.to_bits(), size);
        if let Some(uv) = self.icons.get(&key) {
            return Some(*uv);
        }
        // Larger than the atlas can get is not an icon any more.
        if size == 0 || size > 1024 {
            return None;
        }
        let rgba: Vec<u8> = icon.mask(size).into_iter().flat_map(|a| [255, 255, 255, a]).collect();
        let uv = self.pack(size, size, &rgba)?;
        self.icons.insert(key, uv);
        Some(uv)
    }

    /// Finds room in the atlas, and returns where that is in fractions of it.
    fn pack(&mut self, w: u32, h: u32, rgba: &[u8]) -> Option<[f32; 4]> {
        // Scaled letters also read the pixels around them, so those have to be empty.
        let (wide, high) = (w as usize + 2, h as usize + 2);
        let Some((x, y)) = self.shelves.add(w + 2, h + 2) else {
            self.overflow = true;
            return None;
        };
        let mut framed = vec![0; wide * high * 4];
        for (i, row) in rgba.chunks_exact(w as usize * 4).enumerate() {
            let at = ((i + 1) * wide + 1) * 4;
            framed[at..at + row.len()].copy_from_slice(row);
        }
        unsafe {
            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.atlas));
            self.gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                x as i32,
                y as i32,
                wide as i32,
                high as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&framed)),
            );
        }
        let (x, y, n) = (x + 1, y + 1, self.atlas_size as f32);
        Some([x as f32 / n, y as f32 / n, (x + w) as f32 / n, (y + h) as f32 / n])
    }

    fn clear_glyphs(&mut self, size: u32) {
        self.glyphs.clear();
        self.icons.clear();
        self.shelves = Shelves::new(size);
        if size != self.atlas_size {
            unsafe {
                if let Ok(t) = new_texture(&self.gl, size, size, None, glow::LINEAR) {
                    self.gl.delete_texture(self.atlas);
                    self.atlas = t;
                }
            }
            self.atlas_size = size;
        }
    }

    fn upload(&mut self, t: &Texture) {
        let d = &t.0;
        if !self.images.contains_key(&d.id) {
            let filter = if d.pixelated { glow::NEAREST } else { glow::LINEAR };
            if let Ok(texture) = unsafe { new_texture(&self.gl, d.width, d.height, Some(&d.rgba), filter) } {
                self.images.insert(d.id, Image { texture, mipmaps: false, owner: std::rc::Rc::downgrade(d) });
            }
        }
    }

    fn add_mipmaps(&mut self, t: &Texture) {
        if let Some(i) = self.images.get_mut(&t.0.id).filter(|i| !i.mipmaps && !t.0.pixelated) {
            i.mipmaps = true;
            unsafe {
                self.gl.active_texture(glow::TEXTURE0);
                self.gl.bind_texture(glow::TEXTURE_2D, Some(i.texture));
                self.gl.generate_mipmap(glow::TEXTURE_2D);
                let filter = glow::LINEAR_MIPMAP_LINEAR as i32;
                self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, filter);
            }
        }
    }
}

impl Drop for GlRenderer {
    fn drop(&mut self) {
        unsafe {
            self.views.clean_up(&self.gl, true);
            self.shaders.clean_up(&self.gl, true);
            self.gl.delete_program(self.program);
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_buffer(self.vbo);
            self.gl.delete_texture(self.atlas);
            self.images.values().for_each(|i| self.gl.delete_texture(i.texture));
        }
    }
}

/// Builds a program and sets up its textures.
pub(super) unsafe fn link(gl: &glow::Context, vertex: &str, fragment: &str) -> Result<glow::Program, String> {
    unsafe {
        let program = gl.create_program()?;
        let fail = |e: String| {
            gl.delete_program(program);
            Err(e)
        };
        for (kind, source) in [(glow::VERTEX_SHADER, vertex), (glow::FRAGMENT_SHADER, fragment)] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
            let (works, log) = (gl.get_shader_compile_status(shader), gl.get_shader_info_log(shader));
            gl.attach_shader(program, shader);
            // Only marked for deletion; it goes away together with the program.
            gl.delete_shader(shader);
            if !works {
                return fail(format!("shader error: {log}"));
            }
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return fail(format!("shader link error: {}", gl.get_program_info_log(program)));
        }
        gl.use_program(Some(program));
        gl.uniform_1_i32(gl.get_uniform_location(program, "u_atlas").as_ref(), 0);
        gl.uniform_1_i32(gl.get_uniform_location(program, "u_image").as_ref(), 1);
        Ok(program)
    }
}

pub(super) unsafe fn new_texture(
    gl: &glow::Context,
    w: u32,
    h: u32,
    rgba: Option<&[u8]>,
    filter: u32,
) -> Result<glow::Texture, String> {
    unsafe {
        let t = gl.create_texture()?;
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        for (name, value) in [
            (glow::TEXTURE_MIN_FILTER, filter),
            (glow::TEXTURE_MAG_FILTER, filter),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
        }
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            w as i32,
            h as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(rgba),
        );
        Ok(t)
    }
}
