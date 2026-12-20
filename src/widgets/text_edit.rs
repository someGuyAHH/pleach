//! Several lines of editable text.

use std::rc::Rc;

use crate::{
    cx::Cx,
    draw::Painter,
    edit::{Editor, Outcome},
    geom::{Rect, Vec2, vec2},
    signal::Signal,
    text::TextLayout,
    theme::{Part, State, Style},
    widget::{Cursor, Event, Key, MouseButton, Widget},
    widgets::{
        scroll::{BAR, Scroll},
        settings,
        text_field::CARET,
    },
};

/// A field for longer text. Lines wrap at its width; Tab moves on to the next widget.
#[derive(Clone, Debug, Default)]
pub struct TextEdit {
    ed: Editor,
    placeholder: String,
    read_only: bool,
    scroll: Scroll,
    /// The column that Up and Down try to keep.
    column: Option<f32>,
    dragging: bool,
    /// Scroll to the caret at the next draw.
    follow: bool,
}

/// A paragraph and where it starts, as a byte offset and as a height.
struct Para {
    start: usize,
    y: f32,
    text: Rc<TextLayout>,
}

/// The whole text laid out for the current width. Paragraphs are shaped separately, so an edit
/// only reshapes the one it touches.
struct Page {
    view: Rect,
    height: f32,
    paras: Vec<Para>,
}

impl Page {
    fn caret(&self, byte: usize) -> Vec2 {
        let p = &self.paras[self.paras.partition_point(|p| p.start <= byte) - 1];
        p.text.caret(byte - p.start) + vec2(0.0, p.y)
    }

    fn hit(&self, at: Vec2) -> usize {
        let p = &self.paras[self.paras.partition_point(|p| p.y <= at.y).max(1) - 1];
        p.start + p.text.hit(vec2(at.x, at.y - p.y))
    }
}

impl TextEdit {
    /// Sent with the full text after every edit by the user.
    pub const TEXT_CHANGED: Signal<TextEdit, String> = Signal::new("text_changed");

    pub fn new(text: impl Into<String>) -> Self {
        Self::default().text(text)
    }

    pub fn text(mut self, v: impl Into<String>) -> Self {
        self.set_text(v);
        self
    }

    /// Replaces the text and clears the undo history. Does not send [`TextEdit::TEXT_CHANGED`].
    pub fn set_text(&mut self, v: impl Into<String>) {
        self.ed.reset(v.into().replace("\r\n", "\n").replace('\r', "\n"));
        self.ed.move_to(0, false);
        self.scroll.offset = 0.0;
    }

    pub fn get_text(&self) -> &str {
        self.ed.text()
    }

    settings! {
        /// Shown while the field is empty.
        into placeholder: String, set_placeholder, get_placeholder;
        /// The text can be selected and copied but not changed.
        read_only: bool, set_read_only, get_read_only;
    }

    fn page(&self, cx: &mut Cx, s: &Style) -> Page {
        let view = cx.rect().inset_by(s.padding + s.border_width).inset_xy(0.0, 5.0);
        let lay = |cx: &mut Cx, w: f32| {
            let (mut start, mut y, mut paras) = (0, 0.0, Vec::new());
            for line in self.ed.text().split('\n') {
                let text = cx.shape(line, s, Some((w - CARET).max(1.0)));
                let h = text.size().y;
                paras.push(Para { start, y, text });
                (start, y) = (start + line.len() + 1, y + h);
            }
            (paras, y)
        };
        let (paras, height) = lay(cx, view.w);
        if height <= view.h {
            return Page { view, height, paras };
        }
        let (paras, height) = lay(cx, view.w - BAR + 6.0);
        Page { view, height, paras }
    }

    /// The scroll bar hugs the frame instead of the text.
    fn bar(cx: &Cx, s: &Style, page: &Page) -> Rect {
        Rect { x: page.view.x, w: cx.rect().right() - s.border_width.right - page.view.x, ..page.view }
    }

    /// Keys that depend on how the text is laid out.
    fn layout_key(&mut self, page: &Page, key: Key, shift: bool) -> bool {
        let at = page.caret(self.ed.caret());
        let line = page.paras[0].text.line_height();
        let jump = match key {
            Key::Up => -line,
            Key::Down => line,
            Key::PageUp => -page.view.h,
            Key::PageDown => page.view.h,
            Key::Home => {
                self.ed.move_to(page.hit(vec2(0.0, at.y + line / 2.0)), shift);
                return true;
            }
            Key::End => {
                let end = page.hit(vec2(f32::MAX, at.y + line / 2.0));
                self.ed.move_to(end, shift);
                // Past a soft wrap the caret belongs to the next line, so step back onto this one.
                if page.caret(end).y > at.y {
                    self.ed.step_back(shift);
                }
                return true;
            }
            _ => return false,
        };
        let column = *self.column.get_or_insert(at.x);
        let y = at.y + line / 2.0 + jump;
        let to = if y < 0.0 {
            0
        } else if y > page.height {
            self.ed.text().len()
        } else {
            page.hit(vec2(column, y))
        };
        self.ed.move_to(to, shift);
        true
    }
}

impl Widget for TextEdit {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        let s = cx.style(Part::Field, State::default());
        vec2(120.0, cx.theme().body().line_height() * 3.0 + 10.0 + (s.padding + s.border_width).height())
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let mut s = cx.style(Part::Field, cx.state());
        p.style(cx.rect(), &s);
        let colors = cx.theme().palette;
        if self.read_only {
            s.text = colors.muted;
        }
        let page = self.page(cx, &s);
        let (view, line) = (page.view, page.paras[0].text.line_height());
        let caret = page.caret(self.ed.caret());
        if std::mem::take(&mut self.follow) {
            self.scroll.show(caret.y, caret.y + line, view.h);
        }
        self.scroll.clamp(view.h, page.height);
        let top = view.pos() - vec2(0.0, self.scroll.offset);
        p.push_clip(view.inset_xy(-2.0, 0.0));
        let (from, to) = self.ed.selection();
        let shade = if cx.has_focus() { colors.accent.fade(0.35) } else { colors.ink.fade(0.14) };
        for (i, para) in page.paras.iter().enumerate() {
            let at = top + vec2(0.0, para.y);
            if at.y > view.bottom() {
                break;
            }
            if at.y + para.text.size().y < view.y {
                continue;
            }
            let end = page.paras.get(i + 1).map_or(self.ed.text().len(), |n| n.start - 1);
            if from < to && from <= end && to > para.start {
                let local = |b: usize| b.clamp(para.start, end) - para.start;
                para.text.selection(local(from), local(to)).into_iter().for_each(|r| p.fill(r.translate(at), shade));
                if to > end {
                    // A stub after the text shows that the line break is selected too.
                    let e = para.text.caret(end - para.start);
                    p.fill(Rect::new(at.x + e.x, at.y + e.y, 6.0, line), shade);
                }
            }
            p.text(&para.text, at, s.text);
        }
        if self.ed.text().is_empty() && !self.placeholder.is_empty() {
            let hint = cx.shape(&self.placeholder, &s, Some(view.w));
            p.text(&hint, top, colors.muted);
        }
        if cx.has_focus() && cx.caret_visible() {
            let at = top + caret;
            p.fill(Rect::new(at.x, at.y + 2.0, CARET, line - 4.0).snapped(cx.ui.scale()), s.text);
        }
        p.pop_clip();
        self.scroll.draw(cx, p, Self::bar(cx, &s, &page), page.height);
    }

    fn event(&mut self, cx: &mut Cx, e: &Event) -> bool {
        let s = cx.style(Part::Field, State::default());
        let page = self.page(cx, &s);
        if self.scroll.event(cx, e, Self::bar(cx, &s, &page), page.height) {
            return true;
        }
        let local = |pos: Vec2, scroll: f32| pos - page.view.pos() + vec2(0.0, scroll);
        let out = match e {
            Event::Press { pos, button: MouseButton::Left, clicks, mods } => {
                let b = page.hit(local(*pos, self.scroll.offset));
                match clicks {
                    1 => self.ed.move_to(b, mods.shift),
                    2 => self.ed.select_word(b),
                    _ => self.ed.select_line(b),
                }
                self.dragging = *clicks == 1;
                Outcome::Moved
            }
            Event::Move { pos } if self.dragging => {
                self.ed.move_to(page.hit(local(*pos, self.scroll.offset)), true);
                Outcome::Moved
            }
            Event::Release { .. } => {
                self.dragging = false;
                Outcome::Ignored
            }
            Event::Key(k) if !k.mods.ctrl && self.layout_key(&page, k.key, k.mods.shift) => {
                self.follow = true;
                cx.redraw();
                // Up and Down keep their column; everything else below forgets it.
                if matches!(k.key, Key::Home | Key::End) {
                    self.column = None;
                }
                return true;
            }
            Event::Key(k) => self.ed.key(k, cx.ui.clipboard(), true, self.read_only),
            Event::Text(t) if !self.read_only => {
                if self.ed.insert(t) {
                    Outcome::Changed
                } else {
                    Outcome::Ignored
                }
            }
            _ => Outcome::Ignored,
        };
        if out != Outcome::Ignored {
            (self.follow, self.column) = (true, None);
            cx.redraw();
        }
        if out == Outcome::Changed {
            cx.emit(Self::TEXT_CHANGED, self.ed.text().to_owned());
        }
        out != Outcome::Ignored
    }

    fn focusable(&self) -> bool {
        true
    }

    fn focus_ring(&self) -> bool {
        false
    }

    fn cursor(&self, cx: &Cx, pos: Vec2) -> Cursor {
        if pos.x > cx.rect().right() - BAR { Cursor::Arrow } else { Cursor::Text }
    }

    fn text_caret(&self, cx: &mut Cx) -> Option<Rect> {
        let s = cx.style(Part::Field, State::default());
        let page = self.page(cx, &s);
        let at = page.view.pos() + page.caret(self.ed.caret()) - vec2(0.0, self.scroll.offset);
        (!self.read_only).then(|| Rect::at(at, vec2(CARET, page.paras[0].text.line_height())))
    }
}
