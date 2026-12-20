//! What widgets draw into: a flat list of shapes that any renderer can consume.

use std::{
    path::Path,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use crate::{
    geom::{Color, Rect, Sides, Vec2, vec2},
    images,
    motion::{Look, Placement},
    render::GlSurface,
    shader::Material,
    text::TextLayout,
    theme::Style,
};

/// An image in memory. Cloning is cheap; the renderer uploads it once.
#[derive(Clone)]
pub struct Texture(pub(crate) Rc<TextureData>);

pub(crate) struct TextureData {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub pixelated: bool,
}

/// A number for something the renderer keeps a texture for.
pub(crate) fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Texture {
    /// Builds a texture from RGBA rows, top to bottom. Panics if `rgba` is not `width * height * 4` bytes.
    pub fn from_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        assert_eq!(rgba.len(), width as usize * height as usize * 4, "texture data does not match its size");
        Texture(Rc::new(TextureData { id: next_id(), width, height, rgba, pixelated: false }))
    }

    /// Decodes a PNG file held in memory. JPEG and WebP work as well.
    pub fn from_png(data: &[u8]) -> crate::Result<Self> {
        let img = images::decode(data)?;
        Ok(Self::from_rgba(img.width(), img.height(), img.into_raw()))
    }

    /// Loads a PNG, JPEG or WebP file. This waits until it is done, so use an
    /// [`ImageSource`](crate::ImageSource) for pictures that come and go.
    pub fn load(path: impl AsRef<Path>) -> crate::Result<Self> {
        Self::from_png(&std::fs::read(path)?)
    }

    /// The same image drawn with hard pixel edges when enlarged.
    pub fn pixelated(self) -> Self {
        let d = &self.0;
        let Texture(mut new) = Self::from_rgba(d.width, d.height, d.rgba.clone());
        Rc::get_mut(&mut new).expect("just created").pixelated = true;
        Texture(new)
    }

    pub fn size(&self) -> Vec2 {
        vec2(self.0.width as f32, self.0.height as f32)
    }
}

impl std::fmt::Debug for Texture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Texture({} x {})", self.0.width, self.0.height)
    }
}

/// A shape in one colour, given as an SVG path: what `d` holds in `<path d="...">`.
///
/// It is drawn in the colour of the text around it, and stays sharp at any size. A path with a
/// mistake is drawn up to the mistake, as web browsers do.
///
/// ```
/// # use pleach::prelude::*;
/// const PLAY: Icon = Icon::path("M8 5v14l11-7z", 24.0);
/// let button = Button::new("Play").icon(PLAY);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Icon {
    pub(crate) path: &'static str,
    pub(crate) view: f32,
}

impl Icon {
    /// `view` is the width and height of the area the path is drawn in: 24 for
    /// `viewBox="0 0 24 24"`.
    pub const fn path(path: &'static str, view: f32) -> Self {
        Icon { path, view }
    }

    /// How opaque each pixel is at `size` by `size` pixels.
    pub(crate) fn mask(&self, size: u32) -> Vec<u8> {
        let k = size as f32 / self.view;
        let mut out = vec![0; size as usize * size as usize];
        zeno::Mask::new(self.path)
            .transform(Some(zeno::Transform::scale(k, k)))
            .origin(zeno::Origin::TopLeft)
            .size(size, size)
            .render_into(&mut out, None);
        out
    }
}

/// One shape. Corner radii run clockwise from the top left.
#[derive(Clone)]
pub enum Shape {
    Box {
        rect: Rect,
        radii: [f32; 4],
        fill: Color,
        /// What `fill` turns into towards the bottom.
        gradient: Option<Color>,
        border: Color,
        border_width: Sides,
        /// Turns `fill` and `gradient` into something else.
        material: Option<Material>,
        /// How opaque all of it is. With a material, the colours do not have this in them yet.
        alpha: f32,
    },
    Shadow {
        rect: Rect,
        radii: [f32; 4],
        blur: f32,
        color: Color,
    },
    Line {
        from: Vec2,
        to: Vec2,
        width: f32,
        color: Color,
    },
    /// `scale` enlarges the finished letters around `pos`.
    Text {
        layout: Rc<TextLayout>,
        pos: Vec2,
        color: Color,
        scale: f32,
    },
    /// `rect` is square. `scale` is how much a [`Look`] has already enlarged it.
    Icon {
        rect: Rect,
        icon: Icon,
        color: Color,
        scale: f32,
    },
    /// `uv` picks part of the texture, in fractions.
    Image {
        rect: Rect,
        texture: Texture,
        uv: Rect,
        radii: [f32; 4],
        alpha: f32,
        material: Option<Material>,
    },
    /// What a [`GlView`](crate::GlView) shows.
    /// Drawn at the size of `layout` and stretched to `rect`, which differ
    /// while the node has a [`Look`].
    View {
        rect: Rect,
        layout: Rect,
        surface: GlSurface,
        alpha: f32,
    },
}

impl Shape {
    fn place(&mut self, at: Placement) {
        let k = at.scale;
        match self {
            Shape::Box { rect, radii, border_width, .. } => {
                *rect = at.rect(*rect);
                radii.iter_mut().for_each(|r| *r *= k);
                *border_width = border_width.map(|w| w * k);
            }
            Shape::Shadow { rect, radii, blur, .. } => {
                *rect = at.rect(*rect);
                radii.iter_mut().for_each(|r| *r *= k);
                *blur *= k;
            }
            Shape::Line { from, to, width, .. } => {
                (*from, *to) = (at.point(*from), at.point(*to));
                *width *= k;
            }
            Shape::Text { pos, scale, .. } => {
                *pos = at.point(*pos);
                *scale *= k;
            }
            Shape::Icon { rect, scale, .. } => {
                *rect = at.rect(*rect);
                *scale *= k;
            }
            Shape::Image { rect, radii, .. } => {
                *rect = at.rect(*rect);
                radii.iter_mut().for_each(|r| *r *= k);
            }
            Shape::View { rect, .. } => *rect = at.rect(*rect),
        }
    }
}

/// A shape and the area it may touch.
#[derive(Clone)]
pub struct DrawItem {
    pub shape: Shape,
    pub clip: Rect,
}

/// Everything to draw for one frame, back to front.
#[derive(Clone, Default)]
pub struct DrawList {
    pub items: Vec<DrawItem>,
    /// For shaders, in seconds.
    pub time: f32,
}

/// Records shapes into a [`DrawList`]. Widgets get one in [`Widget::draw`](crate::Widget::draw).
pub struct Painter {
    pub(crate) list: DrawList,
    /// In window coordinates.
    clips: Vec<Rect>,
    pub(crate) alpha: f32,
    /// Whether the current node is inside a disabled one, which fades only once.
    pub(crate) dimmed: bool,
    /// Where the looks of the current node and those around it put things.
    placement: Placement,
    /// Whether a shader that uses the time is in sight.
    pub(crate) lively: bool,
}

impl Painter {
    pub(crate) fn new(area: Rect) -> Self {
        Painter {
            list: DrawList::default(),
            clips: vec![area],
            alpha: 1.0,
            dimmed: false,
            placement: Placement::NONE,
            lively: false,
        }
    }

    /// The area that can be drawn in, in the same coordinates as [`Cx::rect`](crate::Cx::rect).
    pub fn clip(&self) -> Rect {
        self.placement.undo_rect(self.window_clip())
    }

    fn window_clip(&self) -> Rect {
        *self.clips.last().expect("the base clip is never popped")
    }

    /// Draws with a look from now on. Give what this returns to [`Painter::leave`].
    pub(crate) fn enter(&mut self, look: Look, rect: Rect, pixels: f32) -> (f32, Placement) {
        let before = (self.alpha, self.placement);
        let mut at = self.placement.around(look.placement(rect));
        // Text is placed on whole pixels, so everything else moves along with it.
        if at.scale == 1.0 {
            at.offset = vec2((at.offset.x * pixels).round(), (at.offset.y * pixels).round()) * (1.0 / pixels);
        }
        self.placement = at;
        self.alpha *= look.opacity;
        before
    }

    pub(crate) fn leave(&mut self, before: (f32, Placement)) {
        (self.alpha, self.placement) = before;
    }

    /// Runs `f` with drawing limited to `rect`.
    pub fn clipped(&mut self, rect: Rect, f: impl FnOnce(&mut Painter)) {
        self.push_clip(rect);
        f(self);
        self.pop_clip();
    }

    pub(crate) fn push_clip(&mut self, rect: Rect) {
        self.clips.push(self.window_clip().intersect(self.placement.rect(rect)));
    }

    pub(crate) fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn push(&mut self, mut shape: Shape) {
        let clip = self.window_clip();
        if clip.w > 0.0 && clip.h > 0.0 {
            if self.placement != Placement::NONE {
                shape.place(self.placement);
            }
            if let Shape::Box { material: Some(m), rect, .. } | Shape::Image { material: Some(m), rect, .. } = &shape {
                let seen = rect.intersect(clip);
                self.lively |= m.shader.0.uses_time.get() && seen.w > 0.0 && seen.h > 0.0;
            }
            self.list.items.push(DrawItem { shape, clip });
        }
    }

    /// A plain filled rectangle.
    pub fn fill(&mut self, rect: Rect, color: Color) {
        self.rounded(rect, [0.0; 4], color, Color::TRANSPARENT, 0.0);
    }

    pub fn rounded(&mut self, rect: Rect, radii: [f32; 4], fill: Color, border: Color, border_width: f32) {
        let style = Style { fill, border, border_width: border_width.into(), ..Style::default() };
        self.framed(rect, radii, &style);
    }

    fn framed(&mut self, rect: Rect, radii: [f32; 4], s: &Style) {
        let alpha = self.alpha;
        let seen = |c: Color| c.fade(alpha).a > 0;
        let filled = seen(s.fill) || s.gradient.is_some_and(seen) || (s.material.is_some() && alpha > 0.0);
        if rect.w > 0.0 && rect.h > 0.0 && (filled || (seen(s.border) && s.border_width != Sides::default())) {
            let Style { mut fill, mut gradient, mut border, border_width, .. } = *s;
            let (material, mut alpha) = (s.material.clone(), alpha);
            if material.is_none() {
                (fill, gradient, border) = (fill.fade(alpha), gradient.map(|c| c.fade(alpha)), border.fade(alpha));
                alpha = 1.0;
            }
            self.push(Shape::Box { rect, radii, fill, gradient, border, border_width, material, alpha });
        }
    }

    /// Draws the background and border of a [`Style`].
    pub fn style(&mut self, rect: Rect, s: &Style) {
        if let Some(c) = &s.shadow {
            let radii = s.radius.map(|r| if r > 0.0 { (r + c.spread).max(0.0) } else { 0.0 });
            self.cast(rect.inset(-c.spread).translate(c.offset), radii.into(), c.blur, c.color);
        }
        self.framed(rect, s.radius.into(), s);
        if s.lip > 0.0 {
            let inner = rect.inset_by(s.border_width);
            let [.., right, left] = <[f32; 4]>::from(s.radius.inside(s.border_width.bottom));
            let lip = Rect::new(inner.x, inner.bottom() - s.lip, inner.w, s.lip);
            self.rounded(lip, [0.0, 0.0, right, left], s.text.fade(0.16), Color::TRANSPARENT, 0.0);
        }
    }

    pub fn shadow(&mut self, rect: Rect, radius: f32, blur: f32, color: Color) {
        self.cast(rect, [radius; 4], blur, color);
    }

    fn cast(&mut self, rect: Rect, radii: [f32; 4], blur: f32, color: Color) {
        self.push(Shape::Shadow { rect, radii, blur, color: color.fade(self.alpha) });
    }

    pub fn line(&mut self, from: Vec2, to: Vec2, width: f32, color: Color) {
        self.push(Shape::Line { from, to, width, color: color.fade(self.alpha) });
    }

    /// Connected lines through `points`.
    pub fn polyline(&mut self, points: &[Vec2], width: f32, color: Color) {
        for p in points.windows(2) {
            self.line(p[0], p[1], width, color);
        }
    }

    pub fn text(&mut self, layout: &Rc<TextLayout>, pos: Vec2, color: Color) {
        let visible = Rect::at(pos, layout.size()).intersect(self.clip().inset(-4.0));
        if visible.w > 0.0 && visible.h > 0.0 {
            self.push(Shape::Text { layout: layout.clone(), pos, color: color.fade(self.alpha), scale: 1.0 });
        }
    }

    /// Draws an icon as large as fits in the middle of `rect`.
    pub fn icon(&mut self, rect: Rect, icon: Icon, color: Color) {
        let (side, color) = (rect.w.min(rect.h), color.fade(self.alpha));
        if side > 0.0 && color.a > 0 {
            self.push(Shape::Icon { rect: rect.centered(vec2(side, side)), icon, color, scale: 1.0 });
        }
    }

    pub fn image(&mut self, rect: Rect, texture: &Texture, uv: Rect) {
        self.rounded_image(rect, texture, uv, [0.0; 4], None);
    }

    /// Like [`Painter::image`], with round corners and a material.
    pub fn rounded_image(
        &mut self,
        rect: Rect,
        texture: &Texture,
        uv: Rect,
        radii: [f32; 4],
        material: Option<&Material>,
    ) {
        let (texture, material) = (texture.clone(), material.cloned());
        self.push(Shape::Image { rect, texture, uv, radii, alpha: self.alpha, material });
    }

    pub(crate) fn view(&mut self, rect: Rect, surface: &GlSurface) {
        let visible = rect.intersect(self.clip());
        if visible.w > 0.0 && visible.h > 0.0 {
            self.push(Shape::View { rect, layout: rect, surface: surface.clone(), alpha: self.alpha });
        }
    }
}
