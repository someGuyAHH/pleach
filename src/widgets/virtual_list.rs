//! A list whose rows are built by the application, and only while they can be seen.

use std::{
    any::Any,
    collections::{BTreeSet, HashMap},
    fmt,
    ops::Range,
    path::PathBuf,
    rc::Rc,
};

use crate::{
    cx::Cx,
    draw::Painter,
    geom::{Color, Rect, Sides, Vec2, vec2},
    scene::{IntoNode, Scene},
    signal::Signal,
    theme::{Part, State},
    ui::{Place, Ui},
    widget::{Event, Handle, Key, KeyPress, Mods, MouseButton, NodeId, Widget},
    widgets::{
        Control,
        lists::step,
        scroll::{BAR, Scroll},
        settings,
    },
};

/// How far the pointer moves with the button held before it is a drag.
pub(crate) const DRAG_DISTANCE: f32 = 5.0;

/// Sent with [`VirtualList::MENU_REQUESTED`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowMenu {
    pub row: usize,
    /// Where to open the menu: `ui.open_popup(list, Rect::at(menu.pos, Vec2::ZERO), ..)`.
    pub pos: Vec2,
}

/// Sent with [`VirtualList::ROWS_MOVED`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowsMoved {
    /// In order, as they were before the move.
    pub rows: Vec<usize>,
    /// They go in front of the row that had this index before the move. The number of rows means
    /// the end.
    pub to: usize,
}

impl RowsMoved {
    /// Does the same to your own data.
    ///
    /// ```
    /// # use pleach::prelude::*;
    /// let mut songs = vec!["a", "b", "c", "d"];
    /// RowsMoved { rows: vec![0, 1], to: 3 }.apply(&mut songs);
    /// assert_eq!(songs, ["c", "a", "b", "d"]);
    /// ```
    pub fn apply<T>(&self, items: &mut Vec<T>) {
        let mut taken: Vec<T> = self.rows.iter().rev().map(|i| items.remove(*i)).collect();
        taken.reverse();
        let at = self.start();
        items.splice(at..at, taken);
    }

    /// The index of the first one after the move.
    fn start(&self) -> usize {
        self.to - self.rows.iter().filter(|i| **i < self.to).count()
    }

    pub(crate) fn changes_nothing(&self) -> bool {
        self.rows.iter().enumerate().all(|(n, i)| self.start() + n == *i)
    }
}

/// Sent with [`VirtualList::ROWS_DROPPED`].
#[derive(Clone, Debug, PartialEq)]
pub struct RowsDropped {
    /// The list they come from.
    pub from: Handle<VirtualList>,
    /// Which of its rows, in order.
    pub rows: Vec<usize>,
    /// They go in front of this row of the list they were dropped on.
    pub to: usize,
}

/// Something the user drags.
#[derive(Clone, Debug)]
pub enum Dragged {
    Rows {
        from: Handle<VirtualList>,
        rows: Vec<usize>,
    },
    /// A node with [`Ui::set_draggable`]. [`Dragged::value`] reads the value.
    Node {
        from: NodeId,
        value: Rc<dyn Any>,
    },
    /// Files and folders from another program, see [`VirtualList::accepts_files`].
    Files(Vec<PathBuf>),
}

impl Dragged {
    /// What was given to [`Ui::set_draggable`], if it is a `T`.
    pub fn value<T: 'static>(&self) -> Option<&T> {
        match self {
            Dragged::Node { value, .. } => value.downcast_ref(),
            Dragged::Rows { .. } | Dragged::Files(_) => None,
        }
    }
}

/// Sent with [`VirtualList::DROPPED_ONTO`].
#[derive(Clone, Debug)]
pub struct DroppedOnto {
    pub what: Dragged,
    pub row: usize,
}

type BuildFn = Rc<dyn Fn(&mut Ui, usize) -> Scene>;
type BuiltFn = Rc<dyn Fn(&mut Ui, NodeId, usize)>;
type KeyFn = Rc<dyn Fn(&Ui, usize) -> u64>;
/// Answers yes or no about a row.
type AskFn = Rc<dyn Fn(&Ui, usize) -> bool>;
type LabelFn = Rc<dyn Fn(&Ui, &[usize]) -> String>;

/// The closures that tell a list what its rows are.
#[derive(Clone)]
pub(crate) struct RowSource {
    pub build: BuildFn,
    pub on_built: Option<BuiltFn>,
    pub key: Option<KeyFn>,
    pub fixed: Option<AskFn>,
    pub onto: Option<AskFn>,
    pub label: Option<LabelFn>,
}

/// A row that exists.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Row {
    pub index: usize,
    pub node: NodeId,
    pub outdated: bool,
}

#[derive(Clone, Copy, Debug)]
struct Pressed {
    row: usize,
    pos: Vec2,
    /// Whether letting go selects only this row.
    pick: bool,
}

/// A list of any length whose rows are nodes that you build. Only those in sight exist.
///
/// ```
/// # use pleach::prelude::*;
/// # fn build(ui: &mut Ui, parent: NodeId) {
/// let rows = VirtualList::new(32.0, |ui, i| Label::new(ui.state::<Vec<String>>()[i].clone()));
/// let list = ui.add(parent, rows.count(ui.state::<Vec<String>>().len()).v_expand(true));
/// ui.connect(list, VirtualList::ROW_ACTIVATED, |ui, i| println!("Play {}", ui.state::<Vec<String>>()[i]));
/// # }
/// ```
///
/// The list does not know your data. Tell it with [`VirtualList::set_count`] and
/// [`VirtualList::refresh`] when that changes.
pub struct VirtualList {
    pub(crate) source: RowSource,
    height: f32,
    count: usize,
    reorderable: bool,
    draggable: bool,
    accepts_rows: bool,
    accepts_files: bool,

    /// One for each row, as of the last refresh. Empty without a closure for them.
    keys: Vec<u64>,
    fixed: Vec<bool>,
    selected: BTreeSet<usize>,
    /// The row that the keyboard moves from.
    current: Option<usize>,
    /// The other end of a range made with Shift.
    anchor: Option<usize>,

    scroll: Scroll,
    /// Where rows are shown, as of the last layout.
    view: Rect,
    pub(crate) rows: Vec<Row>,
    /// Whether the data changed since the rows were built.
    pub(crate) outdated: bool,
    /// Whether the selection was set after that, and so is meant for the new data.
    chosen: bool,
    reveal: Option<usize>,
    pressed: Option<Pressed>,
    hot: Option<usize>,
}

impl Default for VirtualList {
    fn default() -> Self {
        VirtualList::new(32.0, |_, _| Control)
    }
}

impl fmt::Debug for VirtualList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VirtualList").field("count", &self.count).field("rows", &self.rows).finish_non_exhaustive()
    }
}

impl VirtualList {
    /// Sent when the user selects other rows. [`VirtualList::get_selected`] has them.
    pub const SELECTION_CHANGED: Signal<Self, ()> = Signal::new("selection_changed");
    /// Sent with the index on a double click or Enter.
    pub const ROW_ACTIVATED: Signal<Self, usize> = Signal::new("row_activated");
    /// Sent on a right click, the menu key or Shift+F10.
    pub const MENU_REQUESTED: Signal<Self, RowMenu> = Signal::new("menu_requested");
    /// Sent when the user moves rows within the list. Change your data, and then
    /// [`refresh`](VirtualList::refresh).
    pub const ROWS_MOVED: Signal<Self, RowsMoved> = Signal::new("rows_moved");
    /// Sent by the list that rows of another one were dropped on.
    pub const ROWS_DROPPED: Signal<Self, RowsDropped> = Signal::new("rows_dropped");
    /// Sent when something is dropped onto a row, see [`VirtualList::accepts_onto`].
    pub const DROPPED_ONTO: Signal<Self, DroppedOnto> = Signal::new("dropped_onto");

    /// Every row is `height` high. `build` makes the one with the given index when it comes into
    /// sight, and it is removed when it leaves. So anything that should last belongs in your data.
    pub fn new<N: IntoNode>(height: f32, build: impl Fn(&mut Ui, usize) -> N + 'static) -> Self {
        let build: BuildFn = Rc::new(move |ui, i| build(ui, i).into_scene());
        VirtualList {
            source: RowSource { build, on_built: None, key: None, fixed: None, onto: None, label: None },
            height: height.max(1.0),
            count: 0,
            reorderable: false,
            draggable: false,
            accepts_rows: false,
            accepts_files: false,
            keys: Vec::new(),
            fixed: Vec::new(),
            selected: BTreeSet::new(),
            current: None,
            anchor: None,
            scroll: Scroll::default(),
            view: Rect::ZERO,
            rows: Vec::new(),
            outdated: true,
            chosen: false,
            reveal: None,
            pressed: None,
            hot: None,
        }
    }

    /// Runs with every row that was just built, to connect the signals of what is in it.
    pub fn on_built(mut self, f: impl Fn(&mut Ui, NodeId, usize) + 'static) -> Self {
        self.set_on_built(f);
        self
    }

    /// For closures that need the handle of the list itself.
    pub fn set_on_built(&mut self, f: impl Fn(&mut Ui, NodeId, usize) + 'static) {
        self.source.on_built = Some(Rc::new(f));
        self.refresh();
    }

    /// A number that stays with a row wherever it goes. With it, the selection and the scroll
    /// position follow their rows through a refresh. Without it they go by index.
    pub fn key(mut self, f: impl Fn(&Ui, usize) -> u64 + 'static) -> Self {
        self.source.key = Some(Rc::new(f));
        self
    }

    /// Which rows are headings. They cannot be selected, dragged or activated.
    pub fn fixed(mut self, f: impl Fn(&Ui, usize) -> bool + 'static) -> Self {
        self.source.fixed = Some(Rc::new(f));
        self
    }

    /// Which rows take what is dropped onto them, such as playlists that take songs: rows of other
    /// lists, and nodes with [`Ui::set_draggable`]. Such a row lights up under the pointer. The
    /// list's own rows never land on each other.
    pub fn accepts_onto(mut self, f: impl Fn(&Ui, usize) -> bool + 'static) -> Self {
        self.source.onto = Some(Rc::new(f));
        self
    }

    /// A text that follows the pointer while the given rows are dragged.
    pub fn drag_label(mut self, f: impl Fn(&Ui, &[usize]) -> String + 'static) -> Self {
        self.set_drag_label(f);
        self
    }

    pub fn set_drag_label(&mut self, f: impl Fn(&Ui, &[usize]) -> String + 'static) {
        self.source.label = Some(Rc::new(f));
    }

    settings! {
        /// Whether the user can move rows, with the mouse or Alt+Up and Alt+Down. See
        /// [`VirtualList::ROWS_MOVED`].
        reorderable: bool, set_reorderable, get_reorderable;
        /// Whether rows can be dragged to other lists that accept them.
        draggable: bool, set_draggable, get_draggable;
        /// Whether rows of other lists can be dropped here. See [`VirtualList::ROWS_DROPPED`].
        accepts_rows: bool, set_accepts_rows, get_accepts_rows;
        /// Whether the rows chosen with [`VirtualList::accepts_onto`] also take files from another
        /// program. Files dropped elsewhere still go to [`Ui::on_file_drop`]. Works on X11 only.
        accepts_files: bool, set_accepts_files, get_accepts_files;
    }

    pub fn count(mut self, n: usize) -> Self {
        self.set_count(n);
        self
    }

    /// Changes the number of rows. If it differs, this also refreshes them.
    pub fn set_count(&mut self, n: usize) {
        if n != self.count {
            self.count = n;
            self.refresh();
        }
    }

    pub fn get_count(&self) -> usize {
        self.count
    }

    /// Builds the rows in sight again, because your data changed. Focus stays where it is.
    pub fn refresh(&mut self) {
        (self.outdated, self.chosen) = (true, false);
    }

    /// Builds one row again, if it is in sight.
    pub fn refresh_row(&mut self, row: usize) {
        self.rows.iter_mut().filter(|r| r.index == row).for_each(|r| r.outdated = true);
    }

    /// The selected rows, in order.
    pub fn get_selected(&self) -> Vec<usize> {
        self.selected.iter().copied().collect()
    }

    pub fn is_selected(&self, row: usize) -> bool {
        self.selected.contains(&row)
    }

    /// Does not send [`VirtualList::SELECTION_CHANGED`]. If the data has changed too, refresh first.
    pub fn set_selected(&mut self, rows: impl IntoIterator<Item = usize>) {
        self.selected = rows.into_iter().filter(|i| *i < self.count && (self.outdated || !self.is_fixed(*i))).collect();
        self.current = self.selected.first().copied().or(self.current);
        self.anchor = self.current;
        self.chosen = self.outdated;
    }

    /// The row that the keyboard moves from. Not always a selected one.
    pub fn get_current(&self) -> Option<usize> {
        self.current
    }

    /// Scrolls as little as needed to show a row.
    pub fn scroll_to_row(&mut self, row: usize) {
        self.reveal = Some(row);
    }

    fn is_fixed(&self, row: usize) -> bool {
        self.fixed.get(row).copied().unwrap_or(false)
    }

    // ---- What the interface asks while it lays the list out ----

    /// Takes in new data. Returns where each old row has gone, if that is known.
    pub(crate) fn take_in(&mut self, keys: Vec<u64>, fixed: Vec<bool>) -> impl Fn(usize) -> Option<usize> + use<> {
        let old = std::mem::replace(&mut self.keys, keys);
        let count = self.count;
        let places: Option<HashMap<u64, usize>> =
            (!old.is_empty()).then(|| self.keys.iter().enumerate().map(|(i, k)| (*k, i)).collect());
        let to = move |i: usize| match &places {
            Some(p) => p.get(old.get(i)?).copied(),
            None => (i < count).then_some(i),
        };
        self.fixed = fixed;
        if !std::mem::take(&mut self.chosen) {
            self.selected = self.selected.iter().filter_map(|i| to(*i)).collect();
            let last = count.checked_sub(1);
            // If it is gone, the one that took its place.
            self.current = self.current.and_then(|i| to(i).or_else(|| self.near(i.min(last?), true)));
            self.anchor = self.anchor.and_then(&to).or(self.current);
        }
        let fixed = &self.fixed;
        self.selected.retain(|i| !fixed.get(*i).copied().unwrap_or(false));
        // The first row in sight that is still there keeps its place, unless the list is at its top.
        if self.scroll.offset > 0.0 {
            let kept = self.in_sight().find_map(|i| Some((i, to(i)?)));
            if let Some((was, is)) = kept {
                self.scroll.offset += (is as f32 - was as f32) * self.height;
            }
        }
        for r in &mut self.rows {
            r.outdated = true;
            r.index = to(r.index).unwrap_or(usize::MAX);
        }
        to
    }

    /// Scrolls to where it should be. Returns whether that is somewhere else.
    pub(crate) fn settle(&mut self) -> bool {
        let before = self.scroll.offset;
        if let Some(i) = self.reveal.take()
            && i < self.count
        {
            self.show(i);
        }
        self.scroll.clamp(self.view.h, self.content());
        self.scroll.offset != before
    }

    /// The rows that can be seen at least in part.
    pub(crate) fn in_sight(&self) -> Range<usize> {
        if self.view.h <= 0.0 {
            return 0..0;
        }
        // Forgives rounding, so that a row does not exist for a hundredth of a pixel.
        let first = ((self.scroll.offset + 0.01) / self.height) as usize;
        let last = ((self.scroll.offset + self.view.h - 0.01) / self.height).ceil() as usize;
        first.min(self.count)..last.min(self.count)
    }

    pub(crate) fn current_node(&self) -> Option<NodeId> {
        self.rows.iter().find(|r| Some(r.index) == self.current).map(|r| r.node)
    }

    /// Makes the row current that holds what just got focus.
    pub(crate) fn enter_row(&mut self, node: NodeId) {
        if let Some(r) = self.rows.iter().find(|r| r.node == node && !self.is_fixed(r.index)) {
            self.current = Some(r.index);
        }
    }

    // ---- Dragging, also asked by the interface ----

    pub(crate) fn view(&self) -> Rect {
        self.view
    }

    /// The gap between rows that is closest to a height in the window.
    pub(crate) fn gap_at(&self, y: f32) -> usize {
        let y = y.clamp(self.view.y, self.view.bottom()) - self.view.y + self.scroll.offset;
        let gap = ((y / self.height).round() as usize).min(self.count);
        // Nothing belongs in front of the first heading.
        if gap == 0 && self.is_fixed(0) { 1 } else { gap }
    }

    /// The row at a height in the window, and how far down in it that is, from 0.0 to 1.0.
    pub(crate) fn row_under(&self, y: f32) -> Option<(usize, f32)> {
        let at = (y - self.view.y + self.scroll.offset) / self.height;
        let inside = y >= self.view.y && y < self.view.bottom() && at < self.count as f32;
        inside.then(|| (at as usize, at.fract()))
    }

    /// Returns whether there was anything left to scroll.
    pub(crate) fn scroll_by(&mut self, pixels: f32) -> bool {
        let before = self.scroll.offset;
        self.scroll.offset += pixels;
        self.scroll.clamp(self.view.h, self.content());
        self.scroll.offset != before
    }

    /// Lets the selection follow rows that the application is about to move, if there are no keys
    /// to do that later.
    pub(crate) fn follow(&mut self, moved: &RowsMoved) {
        if self.keys.is_empty() {
            let start = moved.start();
            self.current = self.current.map(|c| moved.rows.iter().position(|r| *r == c).map_or(start, |n| start + n));
            self.selected = (start..start + moved.rows.len()).collect();
            self.anchor = self.current;
        }
        self.reveal = Some(moved.start());
    }

    // ---- Inside the widget ----

    fn content(&self) -> f32 {
        self.count as f32 * self.height
    }

    fn row_rect(&self, i: usize) -> Rect {
        let w = if self.content() > self.view.h + 0.5 { self.view.w - BAR } else { self.view.w };
        // Subtracts whole rows first, since large numbers have few digits left for the rest.
        let first = (self.scroll.offset / self.height).floor();
        let y = (i as f32 - first) * self.height - (self.scroll.offset - first * self.height);
        Rect::new(self.view.x, self.view.y + y, w.max(0.0), self.height)
    }

    fn row_at(&self, pos: Vec2) -> Option<usize> {
        if !self.view.contains(pos) || pos.x >= self.row_rect(0).right() {
            return None;
        }
        let i = ((pos.y - self.view.y + self.scroll.offset) / self.height) as usize;
        (i < self.count).then_some(i)
    }

    fn show(&mut self, i: usize) {
        // Headings come along with the first row under them.
        let first = (0..i).rev().take_while(|n| self.is_fixed(*n)).last().unwrap_or(i);
        let h = self.height;
        self.scroll.show(first as f32 * h, (i + 1) as f32 * h, self.view.h);
        self.scroll.show(i as f32 * h, (i + 1) as f32 * h, self.view.h);
    }

    /// The closest row that can be selected, if possible in the given direction.
    fn near(&self, i: usize, down: bool) -> Option<usize> {
        let free = |i: &usize| !self.is_fixed(*i);
        let (after, before) = ((i..self.count).find(free), (0..(i + 1).min(self.count)).rev().find(free));
        if down { after.or(before) } else { before.or(after) }
    }

    fn select(&mut self, cx: &mut Cx, rows: BTreeSet<usize>) {
        if rows != self.selected {
            self.selected = rows;
            cx.emit(Self::SELECTION_CHANGED, ());
        }
        cx.redraw();
    }

    /// Selects a row as Shift, Ctrl or neither ask for.
    fn pick(&mut self, cx: &mut Cx, i: usize, mods: Mods) {
        self.current = Some(i);
        let rows = if mods.shift {
            let from = *self.anchor.get_or_insert(i);
            (from.min(i)..=from.max(i)).filter(|i| !self.is_fixed(*i)).collect()
        } else {
            self.anchor = Some(i);
            let mut rows = if mods.ctrl { self.selected.clone() } else { BTreeSet::new() };
            if !rows.remove(&i) {
                rows.insert(i);
            }
            rows
        };
        self.select(cx, rows);
    }

    fn open_menu(&mut self, cx: &mut Cx, row: usize, pos: Vec2) {
        if !self.selected.contains(&row) {
            self.pick(cx, row, Mods::NONE);
        }
        self.current = Some(row);
        cx.redraw();
        cx.emit(Self::MENU_REQUESTED, RowMenu { row, pos });
    }

    fn press(&mut self, cx: &mut Cx, pos: Vec2, button: MouseButton, clicks: u32, mods: Mods) {
        self.pressed = None;
        let row = self.row_at(pos);
        let Some(i) = row.filter(|i| !self.is_fixed(*i)) else {
            if row.is_none() && button == MouseButton::Left && mods == Mods::NONE {
                self.select(cx, BTreeSet::new());
            }
            return;
        };
        match button {
            MouseButton::Left => {
                let plain = mods == Mods::NONE;
                // One of several stays selected for now, since they may be dragged together.
                let pick = plain && self.selected.contains(&i);
                if pick {
                    self.current = Some(i);
                    cx.redraw();
                } else {
                    self.pick(cx, i, mods);
                }
                self.pressed = Some(Pressed { row: i, pos, pick });
                if clicks == 2 && plain && !is_popup(cx) {
                    cx.emit(Self::ROW_ACTIVATED, i);
                }
            }
            MouseButton::Right => self.open_menu(cx, i, pos),
            MouseButton::Middle => {}
        }
    }

    fn release(&mut self, cx: &mut Cx, inside: bool) {
        if cx.ui.is_dragging() {
            return cx.ui.later(Ui::drop_dragged);
        }
        let Some(p) = self.pressed.take().filter(|_| inside) else { return };
        if p.pick {
            self.pick(cx, p.row, Mods::NONE);
        }
        // Like in a menu, one click is enough.
        if is_popup(cx) {
            cx.emit(Self::ROW_ACTIVATED, p.row);
        }
    }

    fn drag(&mut self, cx: &mut Cx, pos: Vec2) {
        if cx.ui.is_dragging() {
            return cx.ui.later(Ui::move_drag);
        }
        let Some(p) = self.pressed else { return };
        let far = (pos.x - p.pos.x).hypot(pos.y - p.pos.y) > DRAG_DISTANCE;
        if far && (self.reorderable || self.draggable) && self.selected.contains(&p.row) {
            self.pressed = None;
            let (from, rows) = (cx.id(), self.get_selected());
            cx.ui.later(move |ui| ui.start_row_drag(from, rows));
        }
    }

    fn move_by_key(&mut self, cx: &mut Cx, down: bool) {
        let rows = self.get_selected();
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else { return };
        let to = if down { (last + 2).min(self.count) } else { first.saturating_sub(1) };
        let to = if to == 0 && self.is_fixed(0) { 1 } else { to };
        let moved = RowsMoved { rows, to };
        if !moved.changes_nothing() {
            self.follow(&moved);
            cx.emit(Self::ROWS_MOVED, moved);
            cx.relayout();
        }
    }

    fn key_press(&mut self, cx: &mut Cx, k: &KeyPress) -> bool {
        let m = k.mods;
        match (k.key, self.current) {
            (Key::Menu, Some(i)) | (Key::F(10), Some(i)) if k.key == Key::Menu || m == Mods::SHIFT => {
                self.show(i);
                cx.relayout();
                let r = self.row_rect(i);
                self.open_menu(cx, i, vec2(r.x + 24.0, r.center().y));
            }
            (Key::Enter, Some(i)) if m == Mods::NONE => {
                if !k.repeat {
                    cx.emit(Self::ROW_ACTIVATED, i);
                }
            }
            (Key::Space, Some(i)) if m == Mods::CTRL => self.pick(cx, i, m),
            (Key::Char('a'), _) if m == Mods::CTRL => {
                let all = (0..self.count).filter(|i| !self.is_fixed(*i)).collect();
                self.select(cx, all);
            }
            (Key::Up | Key::Down, _) if m == Mods::ALT && self.reorderable => {
                self.move_by_key(cx, k.key == Key::Down);
            }
            _ if m.alt => return false,
            (key, from) => {
                let page = ((self.view.h / self.height) as usize).max(1);
                let Some(to) = step(key, from, self.count, page) else { return false };
                let down = matches!(key, Key::Down | Key::PageDown | Key::Home);
                let Some(to) = self.near(to, down) else { return true };
                if m.ctrl && !m.shift {
                    self.current = Some(to);
                } else {
                    self.pick(cx, to, Mods { ctrl: false, ..m });
                }
                self.show(to);
                cx.relayout();
            }
        }
        // It may have come from a button inside a row.
        if !is_popup(cx) && !cx.has_focus() {
            let id = cx.id();
            cx.ui.later(move |ui| ui.focus(id));
        }
        true
    }
}

/// Whether the list itself floats above the window, for example as suggestions under a field.
fn is_popup(cx: &Cx) -> bool {
    cx.ui.parent(cx.id()).is_none()
}

/// What a popup has around its rows.
fn popup_edge(cx: &Cx) -> Sides {
    if !is_popup(cx) {
        return Sides::default();
    }
    let s = cx.style(Part::Popup, State::default());
    s.border_width + s.padding
}

impl Widget for VirtualList {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        vec2(110.0, self.count.clamp(1, 3) as f32 * self.height + popup_edge(cx).height())
    }

    fn arrange(&mut self, cx: &mut Cx) {
        self.view = cx.rect().inset_by(popup_edge(cx));
        for r in &self.rows {
            cx.place_in(r.node, self.row_rect(r.index));
        }
        // Rows can only be built while no widget is running.
        cx.ui.update_rows_later(cx.id());
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        if is_popup(cx) {
            p.style(cx.rect(), &cx.style(Part::Popup, State::default()));
        }
        let hot = cx.ui.pointer_inside(cx.id()).filter(|_| !cx.ui.is_dragging() && cx.ui.is_enabled(cx.id()));
        self.hot = hot.and_then(|pos| self.row_at(pos)).filter(|i| !self.is_fixed(*i));
        p.push_clip(self.view);
        for i in self.in_sight() {
            let st = State { on: self.selected.contains(&i), hovered: self.hot == Some(i), ..State::default() };
            p.style(self.row_rect(i).snapped(cx.ui.scale()), &cx.style(Part::Row, st));
        }
        p.pop_clip();
    }

    fn draw_over(&mut self, cx: &mut Cx, p: &mut Painter) {
        let accent = cx.theme().palette.accent;
        let content = self.content();
        p.push_clip(self.view);
        if let Some(i) = self.current.filter(|_| cx.has_focus() && cx.ui.keyboard_focus()) {
            let r = self.row_rect(i).snapped(cx.ui.scale());
            let radius = cx.style(Part::Row, State::default()).radius;
            p.rounded(r, radius.into(), Color::TRANSPARENT, accent, 2.0);
        }
        p.pop_clip();
        let place = cx.ui.drop_place(cx.id());
        if let Some(Place::Row(i)) = place {
            let r = self.row_rect(i).snapped(cx.ui.scale());
            let radius = cx.style(Part::Row, State::default()).radius;
            p.clipped(self.view, |p| p.rounded(r, radius.into(), accent.fade(0.2), accent, 2.0));
        }
        if let Some(Place::Gap(gap)) = place {
            let r = self.row_rect(gap);
            let y = (r.y - 1.0).clamp(self.view.y, (self.view.bottom() - 2.0).max(self.view.y));
            p.fill(Rect { y, h: 2.0, ..r }.snapped(cx.ui.scale()), accent);
        }
        self.scroll.draw(cx, p, self.view, content);
    }

    fn event(&mut self, cx: &mut Cx, e: &Event) -> bool {
        let (view, content) = (self.view, self.content());
        if self.scroll.event(cx, e, view, content) {
            return true;
        }
        match e {
            Event::Press { pos, button, clicks, mods } => {
                self.press(cx, *pos, *button, *clicks, *mods);
                true
            }
            Event::Move { pos } => {
                self.drag(cx, *pos);
                if self.row_at(*pos).filter(|i| !self.is_fixed(*i)) != self.hot {
                    cx.redraw();
                }
                true
            }
            Event::Release { inside, .. } => {
                self.release(cx, *inside);
                true
            }
            Event::Key(k) => self.key_press(cx, k),
            Event::Reveal(target) => {
                let top = target.y - view.y + self.scroll.offset;
                self.scroll.show(top, top + target.h, view.h);
                cx.relayout();
                true
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn focus_ring(&self) -> bool {
        // Otherwise the current row has one.
        self.current.is_none()
    }

    fn clips(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moved_rows_land_in_front_of_the_one_that_was_there() {
        let moved = |rows: &[usize], to| {
            let mut v: Vec<_> = "abcdef".chars().collect();
            let m = RowsMoved { rows: rows.to_vec(), to };
            m.apply(&mut v);
            (v.into_iter().collect::<String>(), m.changes_nothing())
        };
        assert_eq!(moved(&[0], 6), ("bcdefa".into(), false));
        assert_eq!(moved(&[5], 0), ("fabcde".into(), false));
        assert_eq!(moved(&[1, 4], 3), ("acbedf".into(), false));
        assert_eq!(moved(&[2, 3], 3), ("abcdef".into(), true));
        assert_eq!(moved(&[2, 3], 2), ("abcdef".into(), true));
        assert_eq!(moved(&[2, 3], 4), ("abcdef".into(), true));
        assert_eq!(moved(&[], 4), ("abcdef".into(), true));
    }
}
