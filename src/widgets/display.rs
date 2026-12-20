//! Widgets that only show something.

use std::borrow::Cow;

use crate::{
    cx::Cx,
    draw::{Icon, Painter, Texture},
    geom::{Color, Rect, Vec2, vec2},
    images::{ImageSource, Need, Picture},
    layout::Align,
    shader::Material,
    signal::Signal,
    theme::{Part, State, Style},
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

/// Shows a [`Texture`], or a picture that is loaded from an [`ImageSource`] while the interface goes
/// on. Set a `min_size`, since it does not ask for room by itself.
#[derive(Clone, Debug, Default)]
pub struct TextureRect {
    texture: Option<Texture>,
    source: Option<ImageSource>,
    fit: ImageFit,
    radius: f32,
    material: Option<Material>,
    /// What the source gave. Its texture is also in `texture`.
    picture: Option<Picture>,
    /// Whether a signal has told how loading went.
    told: bool,
    failed: bool,
    /// Whether the picture has changed since it was loaded.
    outdated: bool,
}

impl TextureRect {
    /// Sent when the picture from the source is there, with its size in the file.
    pub const LOADED: Signal<Self, Vec2> = Signal::new("loaded");
    /// Sent with the reason when the picture cannot be loaded. It is not tried again before
    /// [`Ui::forget_image`](crate::Ui::forget_image).
    pub const LOAD_FAILED: Signal<Self, String> = Signal::new("load_failed");

    pub fn new(texture: Texture) -> Self {
        Self::default().texture(texture)
    }

    /// Loads a picture on another thread once it can be seen. A plain area marks its place until then.
    pub fn from_source(source: ImageSource) -> Self {
        Self::default().source(source)
    }

    settings! {
        fit: ImageFit, set_fit, get_fit;
        /// How round the corners of the picture are.
        radius: f32, set_radius, get_radius;
        /// A shader that makes something else of the picture.
        into material: Option<Material>, set_material, get_material;
    }

    pub fn texture(mut self, v: impl Into<Option<Texture>>) -> Self {
        self.set_texture(v);
        self
    }

    /// Takes the place of the source.
    pub fn set_texture(&mut self, v: impl Into<Option<Texture>>) {
        *self = TextureRect { texture: v.into(), ..self.empty() };
    }

    /// What is shown right now, also if it came from the source.
    pub fn get_texture(&self) -> &Option<Texture> {
        &self.texture
    }

    pub fn source(mut self, v: impl Into<Option<ImageSource>>) -> Self {
        self.set_source(v);
        self
    }

    /// Takes the place of the texture. Does nothing if it already is the source.
    pub fn set_source(&mut self, v: impl Into<Option<ImageSource>>) {
        let source = v.into();
        if source.is_none() || source != self.source {
            *self = TextureRect { source, ..self.empty() };
        }
    }

    /// The same settings without a picture.
    fn empty(&mut self) -> Self {
        let material = self.material.take();
        TextureRect { fit: self.fit, radius: self.radius, material, ..Self::default() }
    }

    pub fn get_source(&self) -> &Option<ImageSource> {
        &self.source
    }

    /// Returns whether this is news.
    pub(crate) fn receive(&mut self, result: &Result<Picture, String>) -> bool {
        match result {
            Ok(p) => {
                self.texture = Some(p.texture.clone());
                self.picture = Some(p.clone());
                self.outdated = false;
            }
            Err(_) => self.failed = true,
        }
        !std::mem::replace(&mut self.told, true)
    }

    pub(crate) fn reload(&mut self) {
        self.outdated = self.picture.is_some();
        (self.told, self.failed) = (false, false);
    }

    /// Gets the picture, or a better one if the node has grown.
    fn load(&mut self, cx: &mut Cx, source: &ImageSource) {
        let need = Need::new(cx.rect().size() * cx.ui.scale(), self.fit != ImageFit::Contain);
        if !self.outdated && self.picture.as_ref().is_some_and(|p| p.is_enough(need)) {
            // Remembers that it is in use.
            cx.ui.images.cached(source);
            return;
        }
        if self.failed {
            return;
        }
        let mut found = cx.ui.find_picture(cx.id(), source, need);
        if found.is_none() && self.picture.is_none() {
            // A small one is better than none.
            found = cx.ui.images.cached(source).cloned().map(Ok);
        }
        if let Some(result) = found
            && self.receive(&result)
        {
            match result {
                Ok(p) => cx.emit(Self::LOADED, p.size),
                Err(e) => cx.emit(Self::LOAD_FAILED, e),
            }
        }
    }

    fn show(&self, r: Rect, p: &mut Painter) {
        let Some(t) = &self.texture else { return };
        let (size, full) = (self.picture.as_ref().map_or(t.size(), |p| p.size), Rect::new(0.0, 0.0, 1.0, 1.0));
        if size.x <= 0.0 || size.y <= 0.0 {
            return;
        }
        let (sx, sy) = (r.w / size.x, r.h / size.y);
        let (rect, uv) = match self.fit {
            ImageFit::Stretch => (r, full),
            ImageFit::Contain => (r.centered(size * sx.min(sy)), full),
            ImageFit::Cover => (r, full.centered(vec2(sx / sx.max(sy), sy / sx.max(sy)))),
        };
        p.rounded_image(rect, t, uv, [self.radius; 4], self.material.as_ref());
    }
}

impl Widget for TextureRect {
    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let r = cx.rect();
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let Some(source) = self.source.clone() else { return self.show(r, p) };
        self.load(cx, &source);
        let (there, alpha) = (cx.smooth("there", if self.texture.is_some() { 1.0 } else { 0.0 }), p.alpha);
        p.alpha = alpha * (1.0 - there);
        p.rounded(r, [self.radius; 4], cx.theme().palette.line.fade(0.4), Color::TRANSPARENT, 0.0);
        p.alpha = alpha * there;
        self.show(r, p);
        p.alpha = alpha;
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
        let inner = r.inset_by(track.border_width);
        // The full-width shape is clipped, so the bar keeps the track's round ends.
        p.clipped(Rect { w: inner.w * done, ..inner }, |p| {
            let radius = bar.radius.inside(track.border_width.left).at_most(inner.h / 2.0);
            p.style(inner, &Style { radius, ..bar });
        });
    }

    fn catches_mouse(&self) -> bool {
        false
    }
}
