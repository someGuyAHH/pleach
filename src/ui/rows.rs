//! What a [`VirtualList`] needs from the tree: building its rows, and dragging them.

use std::time::Duration;

use super::{Queued, Ui};
use crate::{
    geom::Vec2,
    widget::{Handle, NodeId},
    widgets::{Row, RowsDropped, RowsMoved, VirtualList},
};

/// Rows held this close to the top or bottom of a list scroll it.
const EDGE: f32 = 28.0;

/// How far above or below its list a drag still counts.
const REACH: f32 = 40.0;

/// Rows that the user is dragging.
pub(super) struct RowDrag {
    pub from: NodeId,
    rows: Vec<usize>,
    /// The list they would land in, and in front of which row.
    target: Option<(NodeId, usize)>,
    scrolling: bool,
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
            if let Some(d) = self.drag.as_mut().filter(|d| d.from == id) {
                d.rows = d.rows.iter().filter_map(|i| to(*i)).collect();
                d.rows.sort();
                if d.rows.is_empty() {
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

    // ---- Dragging rows ----

    pub(crate) fn is_dragging_rows(&self) -> bool {
        self.drag.is_some()
    }

    /// Where a list shows that rows would land.
    pub(crate) fn row_gap(&self, list: NodeId) -> Option<usize> {
        self.drag.as_ref()?.target.filter(|t| t.0 == list).map(|t| t.1)
    }

    pub(crate) fn start_row_drag(&mut self, from: NodeId, rows: Vec<usize>) {
        self.hide_tooltip();
        self.drag = Some(RowDrag { from, rows, target: None, scrolling: false });
        self.move_row_drag();
    }

    pub(super) fn cancel_row_drag(&mut self) {
        if self.drag.take().is_some() {
            self.request_redraw();
        }
    }

    /// The list that would take the rows if they were dropped now.
    fn row_target(&self, from: NodeId) -> Option<NodeId> {
        let (p, source) = (self.pointer?, self.list(from)?);
        let takes = |id: NodeId| {
            let list = self.list(id).filter(|_| self.is_enabled(id))?;
            let fits =
                if id == from { list.get_reorderable() } else { source.get_draggable() && list.get_accepts_rows() };
            fits.then_some(id)
        };
        let over = self.hit(p).and_then(|h| self.ancestors(h).find_map(takes));
        over.or_else(|| {
            // Holding rows a little above or below their list scrolls it.
            let (at, view) = (self.placement(from).undo(p), source.view());
            let near = at.x >= view.x && at.x < view.right() && at.y > view.y - REACH && at.y < view.bottom() + REACH;
            takes(from).filter(|_| near)
        })
    }

    /// Follows the pointer.
    pub(crate) fn move_row_drag(&mut self) {
        let Some(from) = self.drag.as_ref().map(|d| d.from) else { return };
        let target = self.row_target(from).and_then(|id| {
            let at = self.placement(id).undo(self.pointer?);
            Some((id, self.list(id)?.gap_at(at.y)))
        });
        let fast = self.drag_speed(target) != 0.0;
        let Some(d) = &mut self.drag else { return };
        d.target = target;
        if fast && !std::mem::replace(&mut d.scrolling, true) {
            self.on_frame(Ui::scroll_for_drag);
        }
        self.request_redraw();
    }

    /// In pixels per second. Faster the closer the pointer is to an edge, or past it.
    fn drag_speed(&self, target: Option<(NodeId, usize)>) -> f32 {
        let speed = || {
            let (id, _) = target?;
            let (y, view) = (self.placement(id).undo(self.pointer?).y, self.list(id)?.view());
            let edge = EDGE.min(view.h / 4.0);
            let past = (y - (view.bottom() - edge)).max(0.0) - (view.y + edge - y).max(0.0);
            Some(past * 12.0)
        };
        speed().unwrap_or(0.0)
    }

    fn scroll_for_drag(&mut self, passed: Duration) -> bool {
        let Some(target) = self.drag.as_ref().map(|d| d.target) else { return false };
        let pixels = self.drag_speed(target) * passed.as_secs_f32();
        let goes_on = passed.is_zero()
            || (pixels != 0.0 && target.and_then(|t| self.list_mut(t.0)).is_some_and(|l| l.scroll_by(pixels)));
        if goes_on {
            self.request_layout();
            self.move_row_drag();
        } else if let Some(d) = &mut self.drag {
            d.scrolling = false;
        }
        goes_on
    }

    pub(crate) fn drop_rows(&mut self) {
        self.move_row_drag();
        self.request_redraw();
        let Some(RowDrag { from, rows, target: Some((list, to)), .. }) = self.drag.take() else { return };
        if list != from {
            let dropped = RowsDropped { from: Handle::new(from), rows, to };
            return self.emit_from(list, VirtualList::ROWS_DROPPED.name(), dropped);
        }
        let moved = RowsMoved { rows, to };
        if !moved.changes_nothing()
            && let Some(l) = self.list_mut(from)
        {
            l.follow(&moved);
            self.emit_from(from, VirtualList::ROWS_MOVED.name(), moved);
            self.request_layout();
        }
    }
}
