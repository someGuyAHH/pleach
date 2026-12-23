//! What a [`VirtualList`] needs from the tree: building its rows, and dragging things to it.

use std::{any::Any, path::PathBuf, rc::Rc, time::Duration};

use super::{Queued, Ui};
use crate::{
    geom::Vec2,
    widget::{Handle, NodeId},
    widgets::{DRAG_DISTANCE, Dragged, DroppedOnto, Row, RowsDropped, RowsMoved, VirtualList},
};

/// Things held this close to the top or bottom of a list scroll it.
const EDGE: f32 = 28.0;

/// How far above or below its list a drag still counts.
const REACH: f32 = 40.0;

/// What the user is dragging.
pub(super) struct Drag {
    pub what: Dragged,
    /// Shown at the pointer.
    pub label: String,
    /// The list under the pointer, and where in it this would land, if anywhere.
    target: Option<(NodeId, Option<Place>)>,
    scrolling: bool,
}

impl Drag {
    /// The node it comes from, if it is one of this window.
    pub fn from(&self) -> Option<NodeId> {
        match &self.what {
            Dragged::Rows { from, .. } => Some(from.id()),
            Dragged::Node { from, .. } => Some(*from),
            Dragged::Files(_) => None,
        }
    }
}

/// Where something would land in a list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Place {
    /// In front of this row.
    Gap(usize),
    /// Onto this row.
    Row(usize),
}

/// A node that can be dragged, see [`Ui::set_draggable`].
pub(super) struct Draggable {
    label: String,
    value: Rc<dyn Any>,
}

impl Ui {
    /// Runs `f` once the widget that is running now has finished.
    pub(crate) fn later(&mut self, f: impl FnOnce(&mut Ui) + 'static) {
        self.queue.push_back(Queued::Call(Box::new(f)));
    }

    pub(crate) fn update_rows_later(&mut self, list: NodeId) {
        self.lists.push(list);
    }

    /// Catches up on rows that could not be built again while the mouse held something in them.
    pub(super) fn build_waiting_rows(&mut self) {
        if std::mem::take(&mut self.rows_wait) {
            self.request_layout();
        }
    }

    fn list(&self, id: NodeId) -> Option<&VirtualList> {
        self.nodes.get(id)?.get()
    }

    fn list_mut(&mut self, id: NodeId) -> Option<&mut VirtualList> {
        self.nodes.get_mut(id)?.get_mut()
    }

    fn is_inside(&self, node: Option<NodeId>, outer: NodeId) -> bool {
        node.is_some_and(|n| self.ancestors(n).any(|a| a == outer))
    }

    /// Where the pointer is, if it is over a node or something in it.
    pub(crate) fn pointer_inside(&self, id: NodeId) -> Option<Vec2> {
        let p = self.pointer.filter(|_| self.is_inside(self.hovered, id))?;
        Some(self.placement(id).undo(p))
    }

    // ---- Building rows ----

    /// Creates and removes rows for every list in this layout.
    pub(super) fn update_lists(&mut self) {
        // More than a few times means that building rows keeps asking for new ones.
        for _ in 0..1000 {
            let Some(id) = self.lists.pop() else { return };
            if self.update_rows(id) {
                let rect = self.node(id).rect;
                // Puts the list back on the stack, in case of more to do.
                self.place(id, rect);
            }
        }
        self.lists.clear();
    }

    /// Returns whether anything has to be placed again.
    fn update_rows(&mut self, id: NodeId) -> bool {
        let Some(list) = self.list_mut(id) else { return false };
        let (source, count) = (list.source.clone(), list.get_count());
        let mut changed = std::mem::take(&mut list.outdated);
        if changed {
            let keys = source.key.as_ref().map_or(Vec::new(), |f| (0..count).map(|i| f(self, i)).collect());
            let fixed = source.fixed.as_ref().map_or(Vec::new(), |f| (0..count).map(|i| f(self, i)).collect());
            let Some(list) = self.list_mut(id) else { return false };
            let to = list.take_in(keys, fixed);
            if let Some(Dragged::Rows { from, rows }) = self.drag.as_mut().map(|d| &mut d.what)
                && from.id() == id
            {
                *rows = rows.iter().filter_map(|i| to(*i)).collect();
                rows.sort();
                if rows.is_empty() {
                    self.drag = None;
                }
            }
        }
        let Some(list) = self.list_mut(id) else { return false };
        changed |= list.settle();
        let sight = list.in_sight();
        if !changed
            && list.rows.len() == sight.len()
            && list.rows.iter().all(|r| !r.outdated && sight.contains(&r.index))
        {
            return false;
        }

        let (focused, held) = (self.focused, self.captured.map(|c| c.0));
        let had_focus = focused != Some(id) && self.is_inside(focused, id);
        let mut rows: Vec<Row> = Vec::new();
        // What is missing, and where focus was in it.
        let mut missing: Vec<(usize, Option<Vec<usize>>)> = Vec::new();
        for r in std::mem::take(&mut self.list_mut(id).expect("just found").rows) {
            let (focus, is_held) = (self.is_inside(focused, r.node), self.is_inside(held, r.node));
            let exists = r.index < count && rows.iter().all(|o| o.index != r.index);
            if exists && (sight.contains(&r.index) || focus || is_held) {
                // A button that is held down can only be released if it stays.
                if !r.outdated || is_held {
                    self.rows_wait |= r.outdated;
                    rows.push(r);
                    continue;
                }
                missing.push((r.index, focus.then(|| self.path(r.node, focused))));
            }
            self.remove(r.node);
            changed = true;
        }
        for i in sight {
            if rows.iter().all(|r| r.index != i) && missing.iter().all(|m| m.0 != i) {
                missing.push((i, None));
            }
        }
        changed |= !missing.is_empty();
        let mut refocus = None;
        for (index, path) in missing {
            let scene = (source.build)(self, index);
            let node = self.grow(scene, Some(id));
            self.node_mut(id).children.push(node);
            if let Some(f) = &source.on_built {
                f(self, node, index);
            }
            if let Some(path) = path {
                refocus = path.iter().try_fold(node, |n, i| self.nodes.get(n)?.children.get(*i).copied());
            }
            rows.push(Row { index, node, outdated: false });
        }
        rows.sort_by_key(|r| r.index);
        self.node_mut(id).children = rows.iter().map(|r| r.node).collect();
        if let Some(list) = self.list_mut(id) {
            list.rows = rows;
        }
        if had_focus && self.focused.is_none() {
            let to = refocus.filter(|n| self.focusable(*n)).unwrap_or(id);
            self.focus_with(to, self.focus_by_keyboard);
        }
        changed
    }

    /// Which child to take at every step from `outer` to a node inside it.
    fn path(&self, outer: NodeId, inner: Option<NodeId>) -> Vec<usize> {
        let way: Vec<_> = inner.map_or(Vec::new(), |n| self.ancestors(n).take_while(|a| *a != outer).collect());
        let mut at = outer;
        let steps = way.iter().rev().map(|n| {
            let i = self.children(at).iter().position(|c| c == n).unwrap_or(0);
            at = *n;
            i
        });
        steps.collect()
    }

    /// Makes the row current that a node sits in, if there is a list around it.
    pub(super) fn enter_row(&mut self, id: NodeId) {
        let way: Vec<_> = self.ancestors(id).collect();
        for pair in way.windows(2) {
            if let Some(list) = self.list_mut(pair[1]) {
                list.enter_row(pair[0]);
            }
        }
    }

    // ---- Dragging ----

    /// Lets the user drag a node onto the rows of a [`VirtualList`] that
    /// [accepts](VirtualList::accepts_onto) it. The list then sends
    /// [`VirtualList::DROPPED_ONTO`] with `value`. The `label` is shown at the pointer meanwhile,
    /// unless it is empty.
    ///
    /// Buttons and the like inside the node keep their own use of the mouse. Call this again to
    /// change the label or the value.
    pub fn set_draggable(&mut self, node: impl Into<NodeId>, label: impl Into<String>, value: impl Any) {
        let id = node.into();
        if self.contains(id) {
            self.draggables.insert(id, Draggable { label: label.into(), value: Rc::new(value) });
        }
    }

    pub fn clear_draggable(&mut self, node: impl Into<NodeId>) {
        self.draggables.remove(&node.into());
    }

    /// Remembers what a press could start to drag. `used_by` is the node that took the press.
    pub(super) fn prepare_drag(&mut self, pos: Vec2, used_by: Option<NodeId>) {
        self.held = None;
        if self.draggables.is_empty() {
            return;
        }
        let front = self.hit_solid(pos, &|n| self.draggables.contains_key(&n));
        let Some(id) = front.and_then(|f| self.ancestors(f).find(|a| self.draggables.contains_key(a))) else { return };
        let inside = used_by != Some(id) && self.is_inside(used_by, id);
        if !inside && self.is_enabled(id) {
            self.held = Some((id, pos));
        }
    }

    /// Starts to drag the node that is held once the pointer has moved far enough.
    pub(super) fn start_node_drag(&mut self, pos: Vec2) {
        let Some((from, at)) = self.held else { return };
        if (pos.x - at.x).hypot(pos.y - at.y) <= DRAG_DISTANCE {
            return;
        }
        self.held = None;
        let Some(d) = self.draggables.get(&from) else { return };
        let (what, label) = (Dragged::Node { from, value: d.value.clone() }, d.label.clone());
        // So that a button which is dragged is not clicked as well.
        self.let_go();
        self.start_drag(what, label);
    }

    pub(super) fn is_dragging_node(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| matches!(d.what, Dragged::Node { .. }))
    }

    pub(super) fn is_dragging_files(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| matches!(d.what, Dragged::Files(_)))
    }

    /// Files are held over the window, which lists can take as well.
    pub(super) fn hold_files(&mut self, files: &[PathBuf]) {
        if self.drag.is_none() || self.is_dragging_files() {
            self.start_drag(Dragged::Files(files.to_vec()), String::new());
        }
    }

    /// The files are gone, or let go. Returns whether a row took these.
    pub(super) fn end_files(&mut self, dropped: Option<&[PathBuf]>) -> bool {
        if !self.is_dragging_files() {
            return false;
        }
        self.move_drag();
        self.files_placed = false;
        self.request_redraw();
        let target = self.drag.take().and_then(|d| d.target);
        let (Some(files), Some((list, Some(Place::Row(row))))) = (dropped, target) else { return false };
        let what = Dragged::Files(files.to_vec());
        self.emit_from(list, VirtualList::DROPPED_ONTO.name(), DroppedOnto { what, row });
        true
    }

    pub(crate) fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Where a list shows that something would land.
    pub(crate) fn drop_place(&self, list: NodeId) -> Option<Place> {
        self.drag.as_ref()?.target.filter(|t| t.0 == list)?.1
    }

    pub(crate) fn start_row_drag(&mut self, from: NodeId, rows: Vec<usize>) {
        let label = self.list(from).and_then(|l| l.source.label.clone()).map_or(String::new(), |f| f(self, &rows));
        self.start_drag(Dragged::Rows { from: Handle::new(from), rows }, label);
    }

    fn start_drag(&mut self, what: Dragged, label: String) {
        self.hide_tooltip();
        self.drag = Some(Drag { what, label, target: None, scrolling: false });
        self.move_drag();
    }

    /// Another program decides when files are not dragged any more, so those stay.
    pub(super) fn cancel_drag(&mut self) {
        self.held = None;
        if !self.is_dragging_files() && self.drag.take().is_some() {
            self.request_redraw();
        }
    }

    /// The list that the pointer drags over, if it wants what is dragged.
    fn drag_target(&self) -> Option<(NodeId, Option<Place>)> {
        let (p, drag) = (self.pointer?, self.drag.as_ref()?);
        let from = drag.from();
        let source = from.and_then(|from| self.list(from));
        let files = matches!(drag.what, Dragged::Files(_));
        if files && !self.files_placed {
            return None;
        }
        // Whether it can go between rows, and onto them.
        let takes = |id: NodeId| {
            let list = self.list(id).filter(|_| self.is_enabled(id))?;
            let onto = list.source.onto.is_some();
            let (between, onto) = match source {
                Some(_) if Some(id) == from => (list.get_reorderable(), false),
                Some(s) => (s.get_draggable() && list.get_accepts_rows(), s.get_draggable() && onto),
                None => (false, onto && (!files || list.get_accepts_files())),
            };
            (between || onto).then_some((id, between, onto))
        };
        let over = self.hit(p).and_then(|h| self.ancestors(h).find_map(takes));
        let (id, between, onto) = over.or_else(|| {
            // Holding rows a little above or below their list scrolls it.
            let (from, view) = (from?, source?.view());
            let at = self.placement(from).undo(p);
            let near = at.x >= view.x && at.x < view.right() && at.y > view.y - REACH && at.y < view.bottom() + REACH;
            takes(from).filter(|_| near)
        })?;
        let (list, y) = (self.list(id)?, self.placement(id).undo(p).y);
        if onto
            && let Some((row, part)) = list.row_under(y)
            && (!between || (0.25..0.75).contains(&part))
            && list.source.onto.as_ref().is_some_and(|f| f(self, row))
        {
            return Some((id, Some(Place::Row(row))));
        }
        Some((id, between.then(|| Place::Gap(list.gap_at(y)))))
    }

    /// Follows the pointer.
    pub(crate) fn move_drag(&mut self) {
        if self.drag.is_none() {
            return;
        }
        let target = self.drag_target();
        let fast = self.drag_speed(target.map(|t| t.0)) != 0.0;
        let Some(d) = &mut self.drag else { return };
        d.target = target;
        if fast && !std::mem::replace(&mut d.scrolling, true) {
            self.on_frame(Ui::scroll_for_drag);
        }
        self.request_redraw();
    }

    /// In pixels per second. Faster the closer the pointer is to an edge, or past it.
    fn drag_speed(&self, list: Option<NodeId>) -> f32 {
        let speed = || {
            let id = list?;
            let (y, view) = (self.placement(id).undo(self.pointer?).y, self.list(id)?.view());
            let edge = EDGE.min(view.h / 4.0);
            let past = (y - (view.bottom() - edge)).max(0.0) - (view.y + edge - y).max(0.0);
            Some(past * 12.0)
        };
        speed().unwrap_or(0.0)
    }

    fn scroll_for_drag(&mut self, passed: Duration) -> bool {
        let Some(drag) = &self.drag else { return false };
        let list = drag.target.map(|t| t.0);
        let pixels = self.drag_speed(list) * passed.as_secs_f32();
        let goes_on = passed.is_zero()
            || (pixels != 0.0 && list.and_then(|l| self.list_mut(l)).is_some_and(|l| l.scroll_by(pixels)));
        if goes_on {
            self.request_layout();
            self.move_drag();
        } else if let Some(d) = &mut self.drag {
            d.scrolling = false;
        }
        goes_on
    }

    pub(crate) fn drop_dragged(&mut self) {
        self.move_drag();
        self.request_redraw();
        let Some(Drag { what, target: Some((list, Some(place))), .. }) = self.drag.take() else { return };
        let to = match place {
            Place::Row(row) => {
                return self.emit_from(list, VirtualList::DROPPED_ONTO.name(), DroppedOnto { what, row });
            }
            Place::Gap(to) => to,
        };
        let Dragged::Rows { from, rows } = what else { return };
        if list != from.id() {
            return self.emit_from(list, VirtualList::ROWS_DROPPED.name(), RowsDropped { from, rows, to });
        }
        let moved = RowsMoved { rows, to };
        if !moved.changes_nothing()
            && let Some(l) = self.list_mut(list)
        {
            l.follow(&moved);
            self.emit_from(list, VirtualList::ROWS_MOVED.name(), moved);
            self.request_layout();
        }
    }
}
