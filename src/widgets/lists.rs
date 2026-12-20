//! Lists of text rows: one that stays put and one that pops up.

use crate::{
    cx::Cx,
    draw::Painter,
    geom::{Rect, Sides, Vec2, vec2},
    layout::Align,
    signal::Signal,
    theme::{Part, State, Style},
    widget::{Event, Key, MouseButton, Widget},
    widgets::{
        activates,
        scroll::{BAR, Scroll},
        settings,
    },
};

/// The padding of fields is for text. Rows have their own.
const LIST_PADDING: Sides = Sides::all(2.0);

/// Rows, scrolling and hover, shared by both lists.
#[derive(Clone, Debug, Default)]
struct Rows {
    items: Vec<String>,
    scroll: Scroll,
    hot: Option<usize>,
}

impl Rows {
    fn height(cx: &Cx) -> f32 {
        cx.theme().control_height - 4.0
    }

    /// The part of the widget that shows rows, inside the border.
    fn view(cx: &Cx, s: &Style, padding: Sides) -> Rect {
        cx.rect().inset_by(s.border_width + padding)
    }

    fn content(&self, cx: &Cx) -> f32 {
        self.items.len() as f32 * Self::height(cx)
    }

    fn at(&self, cx: &Cx, view: Rect, pos: Vec2) -> Option<usize> {
        let right = if self.content(cx) > view.h + 0.5 { view.right() - BAR } else { view.right() };
        if !view.contains(pos) || pos.x >= right {
            return None;
        }
        let i = ((pos.y - view.y + self.scroll.offset) / Self::height(cx)) as usize;
        (i < self.items.len()).then_some(i)
    }

    fn show(&mut self, cx: &Cx, view: Rect, row: usize) {
        let h = Self::height(cx);
        self.scroll.show(row as f32 * h, (row + 1) as f32 * h, view.h);
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter, view: Rect, current: Option<usize>, hot: Option<usize>) {
        let (h, content) = (Self::height(cx), self.content(cx));
        self.scroll.clamp(view.h, content);
        let w = if content > view.h + 0.5 { view.w - BAR } else { view.w };
        let first = (self.scroll.offset / h) as usize;
        let count = (view.h / h).ceil() as usize + 1;
        p.push_clip(view);
        for (i, text) in self.items.iter().enumerate().skip(first).take(count) {
            let row = Rect::new(view.x, view.y + i as f32 * h - self.scroll.offset, w, h).snapped(cx.ui.scale());
            let s = cx.style(Part::Item, State { on: current == Some(i), hovered: hot == Some(i), ..State::default() });
            p.style(row, &s);
            cx.draw_text(p, text, row.inset_by(s.padding), &s, Align::Start);
        }
        p.pop_clip();
        self.scroll.draw(cx, p, view, content);
    }

    /// Handles scrolling and hover. Returns whether the event is fully dealt with.
    fn event(&mut self, cx: &mut Cx, e: &Event, view: Rect) -> bool {
        let content = self.content(cx);
        if self.scroll.event(cx, e, view, content) {
            return true;
        }
        let hot = match e {
            Event::Move { pos } => self.at(cx, view, *pos),
            Event::Leave => None,
            _ => return false,
        };
        if hot != self.hot {
            self.hot = hot;
            cx.redraw();
        }
        false
    }
}

/// Where the arrow and paging keys lead from `from` in a list of `len` rows.
pub(super) fn step(key: Key, from: Option<usize>, len: usize, page: usize) -> Option<usize> {
    let last = len.checked_sub(1)?;
    Some(match (key, from) {
        (Key::Home, _) => 0,
        (Key::End, _) => last,
        (Key::Down | Key::PageDown, None) => 0,
        (Key::Up | Key::PageUp, None) => last,
        (Key::Down, Some(i)) => (i + 1).min(last),
        (Key::Up, Some(i)) => i.saturating_sub(1),
        (Key::PageDown, Some(i)) => (i + page).min(last),
        (Key::PageUp, Some(i)) => i.saturating_sub(page),
        _ => return None,
    })
}

/// A list with one selected row.
#[derive(Clone, Debug, Default)]
pub struct ItemList {
    rows: Rows,
    selected: Option<usize>,
    /// Bring the selection into view at the next draw, once the size is known.
    reveal: bool,
}

impl ItemList {
    /// Sent with the index when the user selects another row.
    pub const ITEM_SELECTED: Signal<ItemList, usize> = Signal::new("item_selected");
    /// Sent with the index on a double click or Enter.
    pub const ITEM_ACTIVATED: Signal<ItemList, usize> = Signal::new("item_activated");

    pub fn new<T: Into<String>>(items: impl IntoIterator<Item = T>) -> Self {
        Self::default().items(items)
    }

    pub fn items<T: Into<String>>(mut self, items: impl IntoIterator<Item = T>) -> Self {
        self.set_items(items);
        self
    }

    /// Replaces all rows. The selected index is kept if it still exists.
    pub fn set_items<T: Into<String>>(&mut self, items: impl IntoIterator<Item = T>) {
        self.rows.items = items.into_iter().map(Into::into).collect();
        self.rows.hot = None;
        self.selected = self.selected.filter(|i| *i < self.rows.items.len());
    }

    pub fn get_items(&self) -> &[String] {
        &self.rows.items
    }

    pub fn selected(mut self, v: impl Into<Option<usize>>) -> Self {
        self.set_selected(v);
        self
    }

    pub fn set_selected(&mut self, v: impl Into<Option<usize>>) {
        self.selected = v.into();
        self.reveal = true;
    }

    pub fn get_selected(&self) -> Option<usize> {
        self.selected.filter(|i| *i < self.rows.items.len())
    }

    fn pick(&mut self, cx: &mut Cx, i: usize) {
        if self.selected != Some(i) {
            self.selected = Some(i);
            cx.emit(Self::ITEM_SELECTED, i);
        }
        self.reveal = true;
        cx.redraw();
    }
}

impl Widget for ItemList {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        let s = cx.style(Part::Field, State::default());
        vec2(110.0, Rows::height(cx) * 3.0 + (s.border_width + LIST_PADDING).height())
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let s = cx.style(Part::Field, cx.state());
        let view = Rows::view(cx, &s, LIST_PADDING);
        if std::mem::take(&mut self.reveal)
            && let Some(i) = self.selected
        {
            self.rows.show(cx, view, i);
        }
        p.style(cx.rect(), &s);
        let hot = self.rows.hot.filter(|_| cx.state().hovered);
        self.rows.draw(cx, p, view, self.selected, hot);
    }

    fn event(&mut self, cx: &mut Cx, e: &Event) -> bool {
        let view = Rows::view(cx, &cx.style(Part::Field, State::default()), LIST_PADDING);
        if self.rows.event(cx, e, view) {
            return true;
        }
        match e {
            Event::Press { pos, button: MouseButton::Left, clicks, .. } => {
                if let Some(i) = self.rows.at(cx, view, *pos) {
                    self.pick(cx, i);
                    if *clicks == 2 {
                        cx.emit(Self::ITEM_ACTIVATED, i);
                    }
                }
                true
            }
            Event::Key(k) if k.key == Key::Enter => {
                if let Some(i) = self.get_selected() {
                    cx.emit(Self::ITEM_ACTIVATED, i);
                }
                self.selected.is_some()
            }
            Event::Key(k) => {
                let page = (view.h / Rows::height(cx)) as usize;
                let to = step(k.key, self.get_selected(), self.rows.items.len(), page);
                to.inspect(|i| self.pick(cx, *i)).is_some()
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        true
    }
}

/// A menu to open with [`Cx::popup`] or [`Ui::open_popup`](crate::Ui::open_popup), or suggestions to
/// put under a field with [`Ui::attach_popup`](crate::Ui::attach_popup). It closes after a choice.
#[derive(Clone, Debug, Default)]
pub struct PopupMenu {
    rows: Rows,
    current: Option<usize>,
    shown: bool,
}

impl PopupMenu {
    /// Sent with the index the user picked.
    pub const ITEM_SELECTED: Signal<PopupMenu, usize> = Signal::new("item_selected");

    pub fn new<T: Into<String>>(items: impl IntoIterator<Item = T>) -> Self {
        let rows = Rows { items: items.into_iter().map(Into::into).collect(), ..Rows::default() };
        PopupMenu { rows, ..Self::default() }
    }

    /// Replaces all rows. The highlighted row stays so if there is still one with the same text.
    pub fn set_items<T: Into<String>>(&mut self, items: impl IntoIterator<Item = T>) {
        let old = std::mem::replace(&mut self.rows.items, items.into_iter().map(Into::into).collect());
        let text = self.current.and_then(|i| old.get(i));
        self.current = text.and_then(|t| self.rows.items.iter().position(|i| i == t));
        self.rows.hot = None;
    }

    pub fn get_items(&self) -> &[String] {
        &self.rows.items
    }

    settings! {
        /// The row that is highlighted when the menu opens.
        into current: Option<usize>, set_current, get_current;
    }

    fn pick(&mut self, cx: &mut Cx, i: usize) {
        cx.emit(Self::ITEM_SELECTED, i);
        cx.ui.close_popup_later(cx.id());
    }
}

impl Widget for PopupMenu {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        let (item, s) = (cx.style(Part::Item, State::default()), cx.style(Part::Popup, State::default()));
        let widest = self.rows.items.iter().map(|i| cx.shape(i, &item, None).size().x).fold(0.0, f32::max);
        let edge = (s.border_width + s.padding).size();
        vec2(widest + item.padding.width() + 8.0 + edge.x, self.rows.content(cx) + edge.y)
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let s = cx.style(Part::Popup, State::default());
        let view = Rows::view(cx, &s, s.padding);
        if !std::mem::replace(&mut self.shown, true)
            && let Some(i) = self.current
        {
            self.rows.show(cx, view, i);
        }
        p.style(cx.rect(), &s);
        self.rows.draw(cx, p, view, self.current, None);
    }

    fn event(&mut self, cx: &mut Cx, e: &Event) -> bool {
        let s = cx.style(Part::Popup, State::default());
        let view = Rows::view(cx, &s, s.padding);
        let scrolled = self.rows.event(cx, e, view);
        if let Event::Move { .. } = e
            && self.rows.hot.is_some()
            && self.rows.hot != self.current
        {
            self.current = self.rows.hot;
            cx.redraw();
        }
        if scrolled {
            return true;
        }
        match e {
            Event::Press { .. } => true,
            Event::Release { pos, .. } => {
                if let Some(i) = self.rows.at(cx, view, *pos) {
                    self.pick(cx, i);
                }
                true
            }
            Event::Key(k) if activates(k) => {
                if let Some(i) = self.current {
                    self.pick(cx, i);
                }
                self.current.is_some()
            }
            Event::Key(k) => {
                let page = (view.h / Rows::height(cx)) as usize;
                let Some(to) = step(k.key, self.current, self.rows.items.len(), page) else { return false };
                self.current = Some(to);
                self.rows.show(cx, view, to);
                cx.redraw();
                true
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn focus_ring(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping_stays_inside_the_list() {
        assert_eq!(step(Key::Down, Some(2), 3, 10), Some(2));
        assert_eq!(step(Key::Up, Some(0), 3, 10), Some(0));
        assert_eq!(step(Key::Down, None, 3, 10), Some(0));
        assert_eq!(step(Key::PageDown, Some(1), 20, 5), Some(6));
        assert_eq!(step(Key::Down, None, 0, 5), None);
        assert_eq!(step(Key::Left, Some(1), 3, 5), None);
    }
}
