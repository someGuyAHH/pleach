//! Widgets that only show something.

use std::borrow::Cow;

use crate::{
    cx::Cx,
    draw::{Icon, Painter, Texture},
    geom::{Color, Rect, Vec2, vec2},
    layout::Align,
    theme::{Part, State},
    widget::Widget,
    widgets::{buttons::icon_size, settings},
};

/// Text the user cannot edit. Variations: `heading`, `muted`.
#[derive(Clone, Debug, Default)]
pub struct Label {
    text: String,
    autowrap: bool,
    ellipsis: bool,
    align: Align,
}

impl Label {
    pub fn new(text: impl Into<String>) -> Self {
        Label { text: text.into(), ..Label::default() }
    }

    settings! {
        into text: String, set_text, get_text;
        /// Breaks long text into lines. The label then grows taller as it gets narrower.
        autowrap: bool, set_autowrap, get_autowrap;
        /// Lets the label get narrower than its text, which then ends in "…". Keeps it to one line,
        /// unless `autowrap` is on.
        ellipsis: bool, set_ellipsis, get_ellipsis;
        /// Where each line sits when the label is wider than it.
        align: Align, set_align, get_align;
    }

    fn one_line(&self) -> Cow<'_, str> {
        if self.text.contains('\n') { self.text.replace('\n', " ").into() } else { (&self.text).into() }
    }
}

impl Widget for Label {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        let s = cx.style(Part::Label, State::default());
        if self.autowrap {
            let w = cx.expected_width(320.0).max(1.0);
            vec2(60.0, cx.shape(&self.text, &s, Some(w)).size().y)
        } else if self.ellipsis {
            let full = cx.shape(&self.one_line(), &s, None).size();
            vec2(full.x.min(24.0), full.y)
        } else {
            cx.shape(&self.text, &s, None).size()
        }
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let (r, s) = (cx.rect(), cx.style(Part::Label, cx.state()));
        if s.fill.a > 0 || s.border.a > 0 {
            p.style(r, &s);
        }
        if self.ellipsis && !self.autowrap {
            cx.draw_text(p, &self.one_line(), r, &s, self.align);
        } else if self.autowrap || self.text.contains('\n') {
            let font = cx.theme().font_for(&s);
            let t = cx.ui.text.layout_in(&self.text, &font, Some(r.w.max(1.0)), self.autowrap, self.align);
            p.clipped(r, |p| p.text(&t, r.pos(), s.text));
        } else {
            cx.draw_text(p, &self.text, r, &s, self.align);
        }
    }

    fn catches_mouse(&self) -> bool {
        false
    }
}

/// How an image fills a rectangle of another shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageFit {
    /// Fill the rectangle and cut off what sticks out.
    #[default]
    Cover,
    /// Show the whole image with space around it.
    Contain,
    Stretch,
}

/// Shows a [`Texture`]. Set a `min_size`, since it does not ask for room by itself.
#[derive(Clone, Debug, Default)]
pub struct TextureRect {
    texture: Option<Texture>,
    fit: ImageFit,
}

impl TextureRect {
    pub fn new(texture: Texture) -> Self {
        TextureRect { texture: Some(texture), fit: ImageFit::Cover }
    }

    settings! {
        into texture: Option<Texture>, set_texture, get_texture;
        fit: ImageFit, set_fit, get_fit;
    }
}

impl Widget for TextureRect {
    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let Some(t) = &self.texture else { return };
        let (r, size, full) = (cx.rect(), t.size(), Rect::new(0.0, 0.0, 1.0, 1.0));
        if size.x <= 0.0 || size.y <= 0.0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let (sx, sy) = (r.w / size.x, r.h / size.y);
        match self.fit {
            ImageFit::Stretch => p.image(r, t, full),
            ImageFit::Contain => p.image(r.centered(size * sx.min(sy)), t, full),
            ImageFit::Cover => {
                let s = sx.max(sy);
                p.image(r, t, full.centered(vec2(sx / s, sy / s)));
            }
        }
    }

    fn catches_mouse(&self) -> bool {
        false
    }
}

/// Shows an [`Icon`] in the colour of the text. It asks for the size of one next to text, so set a
/// `min_size` for a larger one. Variation: `muted`.
#[derive(Clone, Copy, Debug, Default)]
pub struct IconRect {
    icon: Option<Icon>,
}

impl IconRect {
    pub fn new(icon: Icon) -> Self {
        IconRect { icon: Some(icon) }
    }

    pub fn icon(mut self, v: impl Into<Option<Icon>>) -> Self {
        self.set_icon(v);
        self
    }

    pub fn set_icon(&mut self, v: impl Into<Option<Icon>>) {
        self.icon = v.into();
    }

    pub fn get_icon(&self) -> Option<Icon> {
        self.icon
    }
}

impl Widget for IconRect {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        let side = icon_size(&cx.style(Part::Label, State::default()));
        vec2(side, side)
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        if let Some(icon) = self.icon {
            p.icon(cx.rect(), icon, cx.style(Part::Label, cx.state()).text);
        }
    }

    fn catches_mouse(&self) -> bool {
        false
    }
}

/// A plain block of colour.
#[derive(Clone, Copy, Debug, Default)]
pub struct ColorRect {
    color: Color,
}

impl ColorRect {
    pub fn new(color: Color) -> Self {
        ColorRect { color }
    }

    settings! { color: Color, set_color, get_color; }
}

impl Widget for ColorRect {
    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        p.fill(cx.rect(), self.color);
    }

    fn catches_mouse(&self) -> bool {
        false
    }
}

/// A thin line between neighbours. Use [`HSeparator`] in columns and [`VSeparator`] in rows.
#[derive(Clone, Copy, Debug, Default)]
pub struct Separator<const VERTICAL: bool>;

pub type HSeparator = Separator<false>;
pub type VSeparator = Separator<true>;

impl<const V: bool> Widget for Separator<V> {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        let d = cx.theme().gap + cx.theme().border.max(1.0);
        if V { vec2(d, 4.0) } else { vec2(4.0, d) }
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let (r, t) = (cx.rect(), cx.theme());
        let w = t.border.max(1.0);
        p.fill(r.centered(if V { vec2(w, r.h) } else { vec2(r.w, w) }).snapped(cx.ui.scale()), t.palette.line);
    }

    fn catches_mouse(&self) -> bool {
        false
    }
}

/// Shows how far something has come.
#[derive(Clone, Copy, Debug)]
pub struct ProgressBar {
    value: f32,
    max: f32,
}

impl Default for ProgressBar {
    fn default() -> Self {
        ProgressBar { value: 0.0, max: 100.0 }
    }
}

impl ProgressBar {
    pub fn new(value: f32, max: f32) -> Self {
        ProgressBar { value, max }
    }

    settings! {
        value: f32, set_value, get_value;
        max: f32, set_max, get_max;
    }
}

impl Widget for ProgressBar {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        vec2(60.0, (cx.theme().control_height * 0.45).round().max(10.0))
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let r = cx.rect();
        let track = cx.style(Part::Track, State::default());
        let bar = cx.style(Part::Progress, State::default());
        p.style(r, &track);
        let done = if self.max > 0.0 { (self.value / self.max).clamp(0.0, 1.0) } else { 0.0 };
        let inner = r.inset(track.border_width);
        // The full-width shape is clipped, so the bar keeps the track's round ends.
        p.clipped(Rect { w: inner.w * done, ..inner }, |p| {
            p.rounded(
                inner,
                [(bar.radius - track.border_width).clamp(0.0, inner.h / 2.0); 4],
                bar.fill,
                bar.border,
                0.0,
            )
        });
    }

    fn catches_mouse(&self) -> bool {
        false
    }
}
