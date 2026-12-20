//! One line of editable text.

use crate::{
    cx::Cx,
    draw::Painter,
    edit::{Editor, Outcome},
    geom::{Rect, Vec2, vec2},
    signal::Signal,
    theme::{Part, State, Style},
    widget::{Cursor, Event, Key, MouseButton, Widget},
    widgets::settings,
};

pub(crate) const CARET: f32 = 2.0;

/// The editing part of a text field, without a frame. Shared by [`LineEdit`] and `SpinBox`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Field {
    pub ed: Editor,
    scroll: f32,
    dragging: bool,
}

impl Field {
    /// Where text goes inside a framed rectangle.
    pub fn inner(r: Rect, s: &Style) -> Rect {
        r.inset_by(s.padding + s.border_width)
    }

    /// The theme's height for controls, or more if the padding needs it.
    pub fn height(cx: &Cx) -> f32 {
        let (s, t) = (cx.style(Part::Field, State::default()), cx.theme());
        let padding = s.padding.height();
        let need = if padding > 0.0 { t.font_for(&s).line_height() + padding + s.border_width.height() } else { 0.0 };
        t.control_height.max(need)
    }

    pub fn draw(&mut self, cx: &mut Cx, p: &mut Painter, inner: Rect, s: &Style, placeholder: &str) {
        let t = cx.shape(self.ed.text(), s, None);
        let (size, caret) = (t.size(), t.caret(self.ed.caret()).x);
        if cx.has_focus() {
            self.scroll = self.scroll.clamp((caret + CARET - inner.w).max(0.0), caret);
        }
        self.scroll = self.scroll.min((size.x + CARET - inner.w).max(0.0));
        let at = vec2(inner.x - self.scroll, inner.y + (inner.h - size.y) / 2.0);
        let colors = cx.theme().palette;
        // Text may touch the padding, but not the frame.
        p.push_clip(inner.inset_xy(-2.0, 0.0));
        if self.ed.has_selection() {
            let (a, b) = self.ed.selection();
            let color = if cx.has_focus() { colors.accent.fade(0.35) } else { colors.ink.fade(0.14) };
            t.selection(a, b).into_iter().for_each(|r| p.fill(r.translate(at), color));
        }
        if self.ed.text().is_empty() && !placeholder.is_empty() {
            let hint = cx.shape(placeholder, s, None);
            p.text(&hint, at, colors.muted);
        } else {
            p.text(&t, at, s.text);
        }
        if cx.has_focus() && cx.caret_visible() {
            let h = t.line_height();
            p.fill(Rect::new(at.x + caret, at.y + 2.0, CARET, h - 4.0).snapped(cx.ui.scale()), s.text);
        }
        p.pop_clip();
    }

    fn byte_at(&self, cx: &mut Cx, inner: Rect, s: &Style, pos: Vec2) -> usize {
        cx.shape(self.ed.text(), s, None).hit(vec2(pos.x - inner.x + self.scroll, 1.0))
    }

    pub fn caret_rect(&self, cx: &mut Cx, inner: Rect, s: &Style) -> Rect {
        let x = cx.shape(self.ed.text(), s, None).caret(self.ed.caret()).x;
        Rect::new(inner.x + x - self.scroll, inner.y, CARET, inner.h)
    }

    pub fn event(&mut self, cx: &mut Cx, e: &Event, inner: Rect, s: &Style, read_only: bool) -> Outcome {
        let out = match e {
            Event::Press { pos, button: MouseButton::Left, clicks, mods } => {
                let b = self.byte_at(cx, inner, s, *pos);
                match clicks {
                    1 => self.ed.move_to(b, mods.shift),
                    2 => self.ed.select_word(b),
                    _ => self.ed.select_all(),
                }
                self.dragging = *clicks == 1;
                Outcome::Moved
            }
            Event::Move { pos } if self.dragging => {
                let b = self.byte_at(cx, inner, s, *pos);
                self.ed.move_to(b, true);
                Outcome::Moved
            }
            Event::Release { .. } => {
                self.dragging = false;
                Outcome::Ignored
            }
            Event::Key(k) => self.ed.key(k, cx.ui.clipboard(), false, read_only),
            Event::Text(t) if !read_only => {
                if self.ed.insert(&t.replace('\n', " ")) {
                    Outcome::Changed
                } else {
                    Outcome::Ignored
                }
            }
            Event::Focus { by_keyboard: true } => {
                self.ed.select_all();
                Outcome::Moved
            }
            Event::Blur => {
                self.scroll = 0.0;
                Outcome::Moved
            }
            _ => Outcome::Ignored,
        };
        if out != Outcome::Ignored {
            cx.redraw();
        }
        out
    }
}

/// A field for one line of text.
#[derive(Clone, Debug, Default)]
pub struct LineEdit {
    field: Field,
    placeholder: String,
    read_only: bool,
}

impl LineEdit {
    /// Sent with the full text after every edit by the user.
    pub const TEXT_CHANGED: Signal<LineEdit, String> = Signal::new("text_changed");
    /// Sent with the full text when the user presses Enter.
    pub const SUBMITTED: Signal<LineEdit, String> = Signal::new("submitted");

    pub fn new(text: impl Into<String>) -> Self {
        Self::default().text(text)
    }

    pub fn text(mut self, v: impl Into<String>) -> Self {
        self.set_text(v);
        self
    }

    /// Replaces the text and clears the undo history. Does not send [`LineEdit::TEXT_CHANGED`].
    pub fn set_text(&mut self, v: impl Into<String>) {
        self.field.ed.reset(v.into().replace('\n', " "));
    }

    pub fn get_text(&self) -> &str {
        self.field.ed.text()
    }

    pub fn select_all(&mut self) {
        self.field.ed.select_all();
    }

    settings! {
        /// Shown while the field is empty.
        into placeholder: String, set_placeholder, get_placeholder;
        /// The text can be selected and copied but not changed.
        read_only: bool, set_read_only, get_read_only;
    }
}

impl Widget for LineEdit {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        vec2(90.0, Field::height(cx))
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let mut s = cx.style(Part::Field, cx.state());
        p.style(cx.rect(), &s);
        if self.read_only {
            s.text = cx.theme().palette.muted;
        }
        self.field.draw(cx, p, Field::inner(cx.rect(), &s), &s, &self.placeholder);
    }

    fn event(&mut self, cx: &mut Cx, e: &Event) -> bool {
        let s = cx.style(Part::Field, State::default());
        if let Event::Key(k) = e
            && k.key == Key::Enter
        {
            cx.emit(Self::SUBMITTED, self.field.ed.text().to_owned());
            return true;
        }
        let out = self.field.event(cx, e, Field::inner(cx.rect(), &s), &s, self.read_only);
        if out == Outcome::Changed {
            cx.emit(Self::TEXT_CHANGED, self.field.ed.text().to_owned());
        }
        out != Outcome::Ignored
    }

    fn focusable(&self) -> bool {
        true
    }

    fn focus_ring(&self) -> bool {
        false
    }

    fn cursor(&self, _: &Cx, _: Vec2) -> Cursor {
        Cursor::Text
    }

    fn text_caret(&self, cx: &mut Cx) -> Option<Rect> {
        let s = cx.style(Part::Field, State::default());
        (!self.read_only).then(|| self.field.caret_rect(cx, Field::inner(cx.rect(), &s), &s))
    }
}
