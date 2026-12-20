//! What widgets draw into: a flat list of shapes that any renderer can consume.

use std::{
    path::Path,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use crate::{
    geom::{Color, Rect, Vec2, vec2},
    render::GlSurface,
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

    /// Decodes a PNG file held in memory.
    pub fn from_png(data: &[u8]) -> crate::Result<Self> {
        let img = image::load_from_memory(data)?.into_rgba8();
        Ok(Self::from_rgba(img.width(), img.height(), img.into_raw()))
    }

    /// Loads a PNG file.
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

/// One shape. Corner radii run clockwise from the top left.
#[derive(Clone)]
pub enum Shape {
    Box {
        rect: Rect,
        radii: [f32; 4],
        fill: Color,
        border: Color,
        border_width: f32,
    },
    Shadow {
        rect: Rect,
        radius: f32,
        blur: f32,
        color: Color,
    },
    Line {
        from: Vec2,
        to: Vec2,
        width: f32,
        color: Color,
    },
    Text {
        layout: Rc<TextLayout>,
        pos: Vec2,
        color: Color,
    },
    /// `uv` picks part of the texture, in fractions.
    Image {
        rect: Rect,
        texture: Texture,
        uv: Rect,
        alpha: f32,
    },
    /// What a [`GlView`](crate::GlView) shows.
    View {
        rect: Rect,
        surface: GlSurface,
        alpha: f32,
    },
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
}

/// Records shapes into a [`DrawList`]. Widgets get one in [`Widget::draw`](crate::Widget::draw).
pub struct Painter {
    pub(crate) list: DrawList,
    clips: Vec<Rect>,
    pub(crate) alpha: f32,
}

impl Painter {
    pub(crate) fn new(area: Rect) -> Self {
        Painter { list: DrawList::default(), clips: vec![area], alpha: 1.0 }
    }

    pub fn clip(&self) -> Rect {
        *self.clips.last().expect("the base clip is never popped")
    }

    /// Runs `f` with drawing limited to `rect`.
    pub fn clipped(&mut self, rect: Rect, f: impl FnOnce(&mut Painter)) {
        self.push_clip(rect);
        f(self);
        self.pop_clip();
    }

    pub(crate) fn push_clip(&mut self, rect: Rect) {
        self.clips.push(self.clip().intersect(rect));
    }

    pub(crate) fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn push(&mut self, shape: Shape) {
        let clip = self.clip();
        if clip.w > 0.0 && clip.h > 0.0 {
            self.list.items.push(DrawItem { shape, clip });
        }
    }

    /// A plain filled rectangle.
    pub fn fill(&mut self, rect: Rect, color: Color) {
        self.rounded(rect, [0.0; 4], color, Color::TRANSPARENT, 0.0);
    }

    pub fn rounded(&mut self, rect: Rect, radii: [f32; 4], fill: Color, border: Color, border_width: f32) {
        let (fill, border) = (fill.fade(self.alpha), border.fade(self.alpha));
        if rect.w > 0.0 && rect.h > 0.0 && (fill.a > 0 || (border.a > 0 && border_width > 0.0)) {
            self.push(Shape::Box { rect, radii, fill, border, border_width });
        }
    }

    /// Draws the background and border of a [`Style`].
    pub fn style(&mut self, rect: Rect, s: &Style) {
        if let Some(c) = s.shadow {
            self.shadow(rect.translate(vec2(0.0, 5.0)), s.radius, 18.0, c);
        }
        self.rounded(rect, [s.radius; 4], s.fill, s.border, s.border_width);
        if s.lip > 0.0 {
            let inner = rect.inset(s.border_width);
            let r = (s.radius - s.border_width).max(0.0);
            let lip = Rect::new(inner.x, inner.bottom() - s.lip, inner.w, s.lip);
            self.rounded(lip, [0.0, 0.0, r, r], s.text.fade(0.16), Color::TRANSPARENT, 0.0);
        }
    }

    pub fn shadow(&mut self, rect: Rect, radius: f32, blur: f32, color: Color) {
        self.push(Shape::Shadow { rect, radius, blur, color: color.fade(self.alpha) });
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
            self.push(Shape::Text { layout: layout.clone(), pos, color: color.fade(self.alpha) });
        }
    }

    pub fn image(&mut self, rect: Rect, texture: &Texture, uv: Rect) {
        self.push(Shape::Image { rect, texture: texture.clone(), uv, alpha: self.alpha });
    }

    pub(crate) fn view(&mut self, rect: Rect, surface: &GlSurface) {
        let visible = rect.intersect(self.clip());
        if visible.w > 0.0 && visible.h > 0.0 {
            self.push(Shape::View { rect, surface: surface.clone(), alpha: self.alpha });
        }
    }
}
