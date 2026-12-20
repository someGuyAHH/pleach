//! Content that applications draw with OpenGL code of their own. Each view has a texture to draw
//! into, so its content can be clipped, covered and shown again like any picture.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::{CStr, c_void},
    rc::Rc,
};

use glow::HasContext;

use crate::{
    draw::{DrawList, Shape},
    render::gl::{edges, new_texture},
    widget::NodeId,
};

/// What a [`GlView`](crate::GlView) shows, drawn by your own OpenGL code.
///
/// Pleach's OpenGL context, version 3.3 core or later, is current during every call, and its state
/// is at the defaults. Change whatever you need; Pleach puts back everything it relies on.
///
/// ```
/// use pleach::prelude::*;
/// use glow::HasContext; // Any OpenGL loader works.
///
/// /// Plain orange.
/// #[derive(Default)]
/// struct Orange { gl: Option<glow::Context> }
///
/// impl GlContent for Orange {
///     fn setup(&mut self, gl: &GlLoader) -> pleach::Result {
///         self.gl = Some(unsafe { glow::Context::from_loader_function_cstr(|name| gl.get_proc_address(name)) });
///         Ok(())
///     }
///
///     fn draw(&mut self, _: &GlTarget) {
///         let Some(gl) = &self.gl else { return };
///         unsafe {
///             gl.clear_color(1.0, 0.5, 0.0, 1.0);
///             gl.clear(glow::COLOR_BUFFER_BIT);
///         }
///     }
/// }
/// ```
pub trait GlContent: 'static {
    /// Runs once, before the first [`draw`](GlContent::draw). After an error nothing else is called,
    /// and the view sends [`GlView::FAILED`](crate::GlView::FAILED).
    fn setup(&mut self, gl: &GlLoader) -> crate::Result;

    /// Draws a frame. Runs when the view is visible and either has a new size or was passed to
    /// [`Ui::redraw_view`](crate::Ui::redraw_view). Fill the whole target; alpha is ignored.
    fn draw(&mut self, target: &GlTarget);

    /// Runs after the window has shown a frame that [`draw`](GlContent::draw) took part in.
    fn presented(&mut self) {}

    /// Runs once if `setup` succeeded, when the node has been removed or the window closes. Data
    /// stored with [`Ui::insert_state`](crate::Ui::insert_state) is still there at that point.
    fn cleanup(&mut self) {}
}

/// Finds OpenGL functions. It stays at the same address, and works, until
/// [`GlContent::cleanup`] has returned.
pub struct GlLoader(Box<dyn Fn(&CStr) -> *const c_void>);

impl GlLoader {
    pub(crate) fn new(f: impl Fn(&CStr) -> *const c_void + 'static) -> Self {
        GlLoader(Box::new(f))
    }

    /// The address of a function such as `c"glClear"`, or null if the driver does not have it.
    pub fn get_proc_address(&self, name: &CStr) -> *const c_void {
        (self.0)(name)
    }
}

/// Where [`GlContent::draw`] puts its picture.
///
/// The framebuffer is already bound, with the viewport covering all of it. Like a window, it has
/// its origin at the bottom left. It has one `GL_RGBA8` colour attachment and no depth buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlTarget {
    pub framebuffer: u32,
    /// In physical pixels.
    pub width: u32,
    pub height: u32,
}

/// The part of a view that its widget and the renderer share.
#[derive(Clone)]
pub struct GlSurface(pub(crate) Rc<SurfaceData>);

pub(crate) struct SurfaceData {
    pub id: u64,
    content: RefCell<Box<dyn GlContent>>,
    /// Whether a new frame was asked for since the last one.
    pub stale: Cell<bool>,
    pub node: Cell<NodeId>,
}

impl GlSurface {
    pub(crate) fn new(content: impl GlContent) -> Self {
        GlSurface(Rc::new(SurfaceData {
            id: crate::draw::next_id(),
            content: RefCell::new(Box::new(content)),
            stale: Cell::new(true),
            node: Cell::default(),
        }))
    }
}

impl std::fmt::Debug for GlSurface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GlSurface({})", self.0.id)
    }
}

struct Target {
    texture: glow::Texture,
    framebuffer: glow::Framebuffer,
    size: (u32, u32),
}

struct View {
    surface: GlSurface,
    /// Whether `setup` succeeded.
    works: bool,
    target: Option<Target>,
    /// Drawn since the last time the window was shown.
    fresh: bool,
}

/// The views a renderer has met. Holds on to each of them until it has been cleaned up.
pub(crate) struct Views {
    loader: Option<GlLoader>,
    views: HashMap<u64, View>,
    failures: Vec<(NodeId, String)>,
}

impl Views {
    pub fn new(loader: Option<GlLoader>) -> Self {
        Views { loader, views: HashMap::new(), failures: Vec::new() }
    }

    pub fn texture(&self, id: u64) -> Option<glow::Texture> {
        self.views.get(&id)?.target.as_ref().map(|t| t.texture)
    }

    pub fn take_failures(&mut self) -> Vec<(NodeId, String)> {
        std::mem::take(&mut self.failures)
    }

    /// Lets every view in `list` that needs it draw a new frame.
    pub unsafe fn update(&mut self, gl: &glow::Context, list: &DrawList, scale: f32) {
        for item in &list.items {
            if let Shape::View { layout, surface, .. } = &item.shape {
                let [left, top, right, bottom] = edges(*layout, scale);
                unsafe { self.update_one(gl, surface, ((right - left) as u32, (bottom - top) as u32)) };
            }
        }
    }

    unsafe fn update_one(&mut self, gl: &glow::Context, surface: &GlSurface, size: (u32, u32)) {
        let data = &*surface.0;
        let known = self.views.get(&data.id);
        let same_size = known.is_some_and(|v| !v.works || v.target.as_ref().is_some_and(|t| t.size == size));
        if size.0 == 0 || size.1 == 0 || (same_size && !data.stale.get()) {
            return;
        }
        unsafe {
            if known.is_none() {
                let mut content = data.content.borrow_mut();
                let result = match &self.loader {
                    Some(loader) => with_defaults(gl, || content.setup(loader)),
                    None => Err("this renderer was made without a GlLoader".into()),
                };
                let works = result.is_ok();
                if let Err(e) = result {
                    self.failures.push((data.node.get(), e.to_string()));
                }
                let view = View { surface: surface.clone(), works, target: None, fresh: false };
                self.views.insert(data.id, view);
            }
            let view = self.views.get_mut(&data.id).expect("just added");
            data.stale.set(false);
            if view.works {
                if !same_size {
                    if let Some(old) = view.target.take() {
                        old.delete(gl);
                    }
                    view.target = Target::new(gl, size);
                }
                if let Some(t) = &view.target {
                    let target = GlTarget { framebuffer: t.framebuffer.0.get(), width: t.size.0, height: t.size.1 };
                    with_defaults(gl, || {
                        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(t.framebuffer));
                        gl.viewport(0, 0, size.0 as i32, size.1 as i32);
                        data.content.borrow_mut().draw(&target);
                    });
                    view.fresh = true;
                }
            }
        }
    }

    /// Tells the views that drew something for this frame that it is on the screen.
    pub unsafe fn presented(&mut self, gl: &glow::Context) {
        for v in self.views.values_mut() {
            if std::mem::take(&mut v.fresh) {
                unsafe { with_defaults(gl, || v.surface.0.content.borrow_mut().presented()) };
            }
        }
    }

    /// Cleans up the views whose node is gone, or all of them.
    pub unsafe fn clean_up(&mut self, gl: &glow::Context, all: bool) {
        self.views.retain(|_, v| {
            let used = !all && Rc::strong_count(&v.surface.0) > 1;
            if !used {
                unsafe {
                    if v.works {
                        with_defaults(gl, || v.surface.0.content.borrow_mut().cleanup());
                    }
                    if let Some(t) = v.target.take() {
                        t.delete(gl);
                    }
                }
            }
            used
        });
    }
}

impl Target {
    unsafe fn new(gl: &glow::Context, size: (u32, u32)) -> Option<Self> {
        unsafe {
            let texture = new_texture(gl, size.0, size.1, None, glow::LINEAR).ok()?;
            let Ok(framebuffer) = gl.create_framebuffer() else {
                gl.delete_texture(texture);
                return None;
            };
            let target = Target { texture, framebuffer, size };
            let before = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            let (at, kind) = (glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D);
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, at, kind, Some(texture), 0);
            // Larger than the driver allows, for example.
            let complete = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
            gl.bind_framebuffer(glow::FRAMEBUFFER, before);
            if !complete {
                target.delete(gl);
                return None;
            }
            Some(target)
        }
    }

    unsafe fn delete(self, gl: &glow::Context) {
        unsafe {
            gl.delete_framebuffer(self.framebuffer);
            gl.delete_texture(self.texture);
        }
    }
}

/// Runs foreign code between two resets, so that neither side sees what the other one left behind.
/// Afterwards the same framebuffer is bound as before.
unsafe fn with_defaults<R>(gl: &glow::Context, f: impl FnOnce() -> R) -> R {
    unsafe {
        let before = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
        reset(gl);
        let r = f();
        reset(gl);
        gl.bind_framebuffer(glow::FRAMEBUFFER, before);
        r
    }
}

/// Puts the state of the context back to what the OpenGL specification starts with, as far as it
/// can affect drawing.
///
/// `GL_DITHER` is left alone: it makes no difference with 8 bits per channel, and mpv wants it to
/// stay off once it has turned it off.
unsafe fn reset(gl: &glow::Context) {
    unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.bind_renderbuffer(glow::RENDERBUFFER, None);
        gl.use_program(None);
        gl.bind_vertex_array(None);
        for buffer in [
            glow::ARRAY_BUFFER,
            glow::COPY_READ_BUFFER,
            glow::COPY_WRITE_BUFFER,
            glow::PIXEL_PACK_BUFFER,
            glow::PIXEL_UNPACK_BUFFER,
            glow::UNIFORM_BUFFER,
        ] {
            gl.bind_buffer(buffer, None);
        }
        // Pleach uses the first two. The others are for views that follow each other.
        for unit in (0..8).rev() {
            gl.active_texture(glow::TEXTURE0 + unit);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.bind_sampler(unit, None);
        }

        for state in [
            glow::BLEND,
            glow::COLOR_LOGIC_OP,
            glow::CULL_FACE,
            glow::DEPTH_CLAMP,
            glow::DEPTH_TEST,
            glow::FRAMEBUFFER_SRGB,
            glow::POLYGON_OFFSET_FILL,
            glow::POLYGON_OFFSET_LINE,
            glow::PRIMITIVE_RESTART,
            glow::PROGRAM_POINT_SIZE,
            glow::RASTERIZER_DISCARD,
            glow::SAMPLE_ALPHA_TO_COVERAGE,
            glow::SAMPLE_ALPHA_TO_ONE,
            glow::SAMPLE_COVERAGE,
            glow::SAMPLE_MASK,
            glow::SCISSOR_TEST,
            glow::STENCIL_TEST,
            glow::TEXTURE_CUBE_MAP_SEAMLESS,
        ] {
            gl.disable(state);
        }
        (0..8).for_each(|i| gl.disable(glow::CLIP_DISTANCE0 + i));
        gl.enable(glow::MULTISAMPLE);

        gl.color_mask(true, true, true, true);
        gl.clear_color(0.0, 0.0, 0.0, 0.0);
        gl.blend_equation(glow::FUNC_ADD);
        gl.blend_func(glow::ONE, glow::ZERO);
        gl.blend_color(0.0, 0.0, 0.0, 0.0);
        gl.depth_mask(true);
        gl.depth_func(glow::LESS);
        gl.depth_range_f64(0.0, 1.0);
        gl.clear_depth_f64(1.0);
        gl.stencil_mask(u32::MAX);
        gl.stencil_func(glow::ALWAYS, 0, u32::MAX);
        gl.stencil_op(glow::KEEP, glow::KEEP, glow::KEEP);
        gl.clear_stencil(0);
        gl.cull_face(glow::BACK);
        gl.front_face(glow::CCW);
        gl.polygon_mode(glow::FRONT_AND_BACK, glow::FILL);
        gl.polygon_offset(0.0, 0.0);
        gl.line_width(1.0);

        for (name, value) in [
            (glow::UNPACK_ALIGNMENT, 4),
            (glow::UNPACK_ROW_LENGTH, 0),
            (glow::UNPACK_IMAGE_HEIGHT, 0),
            (glow::UNPACK_SKIP_PIXELS, 0),
            (glow::UNPACK_SKIP_ROWS, 0),
            (glow::UNPACK_SKIP_IMAGES, 0),
            (glow::UNPACK_SWAP_BYTES, 0),
            (glow::UNPACK_LSB_FIRST, 0),
            (glow::PACK_ALIGNMENT, 4),
            (glow::PACK_ROW_LENGTH, 0),
            (glow::PACK_SKIP_PIXELS, 0),
            (glow::PACK_SKIP_ROWS, 0),
            (glow::PACK_SWAP_BYTES, 0),
            (glow::PACK_LSB_FIRST, 0),
        ] {
            gl.pixel_store_i32(name, value);
        }
    }
}
