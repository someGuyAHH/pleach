//! Widgets that arrange their children.

use crate::{
    cx::Cx,
    draw::Painter,
    geom::{Rect, Sides, Vec2, vec2},
    layout::{Align, GridTracks, Track, stretch, with_gaps},
    signal::Signal,
    theme::{Part, State},
    widget::{Cursor, Event, Key, NodeId, Widget},
    widgets::{
        scroll::{BAR, Scroll},
        settings,
    },
};

/// A plain node. Its children sit where their `anchor` says. On its own it makes a good spacer.
#[derive(Clone, Copy, Debug, Default)]
pub struct Control;

impl Widget for Control {
    fn catches_mouse(&self) -> bool {
        false
    }
}

/// Children side by side ([`HBoxContainer`]) or stacked ([`VBoxContainer`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct BoxContainer<const VERTICAL: bool> {
    gap: Option<f32>,
    align: Align,
}

pub type HBoxContainer = BoxContainer<false>;
pub type VBoxContainer = BoxContainer<true>;

impl<const V: bool> BoxContainer<V> {
    pub fn new() -> Self {
        Self::default()
    }

    settings! {
        /// Space between children. The theme decides if this is not set.
        into gap: Option<f32>, set_gap, get_gap;
        /// Where the children gather when none of them expands.
        align: Align, set_align, get_align;
    }
}

impl<const V: bool> Widget for BoxContainer<V> {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        let gap = self.gap.unwrap_or(cx.theme().gap);
        let mins: Vec<_> = cx.children().into_iter().map(|c| cx.min_of(c)).collect();
        let (w, h) = (mins.iter().map(|m| m.x), mins.iter().map(|m| m.y));
        if V { vec2(w.fold(0.0, f32::max), with_gaps(h, gap)) } else { vec2(with_gaps(w, gap), h.fold(0.0, f32::max)) }
    }

    fn arrange(&mut self, cx: &mut Cx) {
        let (kids, r, gap) = (cx.children(), cx.rect(), self.gap.unwrap_or(cx.theme().gap));
        let tracks: Vec<_> = kids
            .iter()
            .map(|c| {
                let (m, p) = (cx.min_of(*c), cx.child_props(*c));
                Track::new(if V { m.y } else { m.x }, if V { p.v_expand } else { p.h_expand }, p.stretch_ratio)
            })
            .collect();
        let total = if V { r.h } else { r.w } - gap * kids.len().saturating_sub(1) as f32;
        let sizes = stretch(&tracks, total);
        let spare = (total - sizes.iter().sum::<f32>()).max(0.0);
        let mut at = match self.align {
            Align::Fill | Align::Start => 0.0,
            Align::Center => spare / 2.0,
            Align::End => spare,
        };
        for (c, s) in kids.into_iter().zip(sizes) {
            let slot = if V { Rect::new(r.x, r.y + at, r.w, s) } else { Rect::new(r.x + at, r.y, s, r.h) };
            cx.place_in(c, slot);
            at += s + gap;
        }
    }

    fn catches_mouse(&self) -> bool {
        false
    }
}

/// Children in rows of `columns`. A column or row expands if any child in it does.
#[derive(Clone, Copy, Debug)]
pub struct GridContainer {
    columns: usize,
    gap: Option<f32>,
}

impl Default for GridContainer {
    fn default() -> Self {
        GridContainer { columns: 1, gap: None }
    }
}

impl GridContainer {
    pub fn new(columns: usize) -> Self {
        GridContainer { columns, gap: None }
    }

    settings! {
        columns: usize, set_columns, get_columns;
        /// Space between cells. The theme decides if this is not set.
        into gap: Option<f32>, set_gap, get_gap;
    }

    fn tracks(&self, cx: &mut Cx) -> GridTracks {
        let cells: Vec<_> = cx
            .children()
            .into_iter()
            .map(|c| {
                let (m, p) = (cx.min_of(c), cx.child_props(c));
                (m, p.h_expand, p.v_expand)
            })
            .collect();
        GridTracks::new(self.columns, &cells)
    }
}

impl Widget for GridContainer {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        self.tracks(cx).min_size(self.gap.unwrap_or(cx.theme().gap))
    }

    fn arrange(&mut self, cx: &mut Cx) {
        let (r, gap, t) = (cx.rect(), self.gap.unwrap_or(cx.theme().gap), self.tracks(cx));
        let spans = |tracks: &[Track], from: f32, len: f32| {
            let mut at = from;
            let sizes = stretch(tracks, len - gap * tracks.len().saturating_sub(1) as f32);
            let mut span = |s: f32| {
                at += s + gap;
                (at - s - gap, s)
            };
            sizes.into_iter().map(&mut span).collect::<Vec<_>>()
        };
        let (cols, rows) = (spans(&t.cols, r.x, r.w), spans(&t.rows, r.y, r.h));
        for (i, c) in cx.children().into_iter().enumerate() {
            let ((x, w), (y, h)) = (cols[i % self.columns.max(1)], rows[i / self.columns.max(1)]);
            cx.place_in(c, Rect::new(x, y, w, h));
        }
    }

    fn catches_mouse(&self) -> bool {
        false
    }
}

/// Children side by side, starting a new row whenever the next one does not fit.
#[derive(Clone, Copy, Debug, Default)]
pub struct FlowContainer {
    even: bool,
    gap: Option<f32>,
}

impl FlowContainer {
    pub fn new() -> Self {
        Self::default()
    }

    settings! {
        /// Makes all children equally wide, so that they fill the row. They are at least as wide as
        /// the widest one needs.
        even: bool, set_even, get_even;
        /// Space between children and between rows. The theme decides if this is not set.
        into gap: Option<f32>, set_gap, get_gap;
    }

    /// The slot of every child in `width`, relative to the top left corner, and the height of it all.
    fn slots(&self, cx: &mut Cx, width: f32) -> (Vec<(NodeId, Rect)>, f32) {
        let gap = self.gap.unwrap_or(cx.theme().gap);
        let widest = cx.largest_min().x;
        let columns = ((width + gap) / (widest + gap).max(1.0)).floor().max(1.0);
        let even = (width - gap * (columns - 1.0)) / columns;
        let mut slots: Vec<(NodeId, Rect)> = Vec::new();
        let (mut at, mut high, mut first) = (Vec2::ZERO, 0.0f32, 0);
        for c in cx.children() {
            let min = cx.min_of(c);
            let w = if self.even { even } else { min.x };
            // Allows for rounding, so that the last of some even children still fits.
            if slots.len() > first && at.x + w > width + 0.5 {
                slots[first..].iter_mut().for_each(|s| s.1.h = high);
                first = slots.len();
                at = vec2(0.0, at.y + high + gap);
                high = 0.0;
            }
            slots.push((c, Rect::at(at, vec2(w, 0.0))));
            at.x += w + gap;
            high = high.max(min.y);
        }
        slots[first..].iter_mut().for_each(|s| s.1.h = high);
        (slots, at.y + high)
    }
}

impl Widget for FlowContainer {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        let width = cx.expected_width(320.0);
        vec2(cx.largest_min().x, self.slots(cx, width).1)
    }

    fn arrange(&mut self, cx: &mut Cx) {
        let r = cx.rect();
        for (c, slot) in self.slots(cx, r.w).0 {
            cx.place_in(c, slot.translate(r.pos()));
        }
    }

    fn catches_mouse(&self) -> bool {
        false
    }
}

fn arrange_inset(cx: &mut Cx, d: Sides) {
    let inner = cx.rect().inset_by(d);
    for c in cx.children() {
        cx.place_in(c, inner);
    }
}

/// Keeps space around its children.
#[derive(Clone, Copy, Debug)]
pub struct MarginContainer {
    margin: f32,
}

impl Default for MarginContainer {
    fn default() -> Self {
        MarginContainer { margin: 12.0 }
    }
}

impl MarginContainer {
    pub fn new(margin: f32) -> Self {
        MarginContainer { margin }
    }

    settings! { margin: f32, set_margin, get_margin; }
}

impl Widget for MarginContainer {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        cx.largest_min() + vec2(self.margin, self.margin) * 2.0
    }

    fn arrange(&mut self, cx: &mut Cx) {
        arrange_inset(cx, self.margin.into());
    }

    fn catches_mouse(&self) -> bool {
        false
    }
}

/// Draws a raised surface behind its children.
#[derive(Clone, Copy, Debug, Default)]
pub struct PanelContainer {
    padding: Option<f32>,
}

impl PanelContainer {
    pub fn new() -> Self {
        Self::default()
    }

    settings! {
        /// Space inside the edge. The theme decides if this is not set.
        into padding: Option<f32>, set_padding, get_padding;
    }

    fn inset(&self, cx: &Cx) -> Sides {
        self.padding.map_or_else(|| cx.style(Part::Panel, State::default()).padding, Sides::all)
    }
}

impl Widget for PanelContainer {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        cx.largest_min() + self.inset(cx).size()
    }

    fn arrange(&mut self, cx: &mut Cx) {
        arrange_inset(cx, self.inset(cx));
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        p.style(cx.rect(), &cx.style(Part::Panel, State::default()));
    }
}

/// Keeps its children at their minimum size, in the middle.
#[derive(Clone, Copy, Debug, Default)]
pub struct CenterContainer;

impl Widget for CenterContainer {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        cx.largest_min()
    }

    fn arrange(&mut self, cx: &mut Cx) {
        for c in cx.children() {
            let min = cx.min_of(c);
            cx.place(c, cx.rect().centered(min));
        }
    }

    fn catches_mouse(&self) -> bool {
        false
    }
}

/// Two children with a handle between them that the user can drag.
#[derive(Clone, Copy, Debug, Default)]
pub struct SplitContainer<const VERTICAL: bool> {
    split: f32,
    grab: Option<f32>,
}

/// Left and right.
pub type HSplitContainer = SplitContainer<false>;
/// Top and bottom.
pub type VSplitContainer = SplitContainer<true>;

const SPLIT: f32 = 10.0;

impl<const V: bool> SplitContainer<V> {
    /// Sent with the new size of the first child while the handle is dragged.
    pub const DRAGGED: Signal<Self, f32> = Signal::new("dragged");

    pub fn new(split: f32) -> Self {
        SplitContainer { split, grab: None }
    }

    settings! {
        /// Size of the first child. It is kept within what both children can take.
        split: f32, set_split, get_split;
    }

    fn handle(&self, cx: &Cx) -> Option<Rect> {
        let first = *cx.children().first()?;
        let (r, a) = (cx.rect(), cx.ui.rect(first));
        Some(if V { Rect::new(r.x, a.bottom(), r.w, SPLIT) } else { Rect::new(a.right(), r.y, SPLIT, r.h) })
    }
}

impl<const V: bool> Widget for SplitContainer<V> {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        let mins: Vec<_> = cx.children().into_iter().map(|c| cx.min_of(c)).collect();
        let (w, h) = (mins.iter().map(|m| m.x), mins.iter().map(|m| m.y));
        if V {
            vec2(w.fold(0.0, f32::max), with_gaps(h, SPLIT))
        } else {
            vec2(with_gaps(w, SPLIT), h.fold(0.0, f32::max))
        }
    }

    fn arrange(&mut self, cx: &mut Cx) {
        let (kids, r) = (cx.children(), cx.rect());
        let [a, b, ..] = kids[..] else {
            kids.into_iter().for_each(|c| cx.place_in(c, r));
            return;
        };
        let len = |m: Vec2| if V { m.y } else { m.x };
        let (min_a, min_b) = (len(cx.min_of(a)), len(cx.min_of(b)));
        let total = len(r.size());
        let s = self.split.min(total - SPLIT - min_b).max(min_a).round();
        let (first, second) = if V {
            (Rect { h: s, ..r }, Rect::new(r.x, r.y + s + SPLIT, r.w, total - s - SPLIT))
        } else {
            (Rect { w: s, ..r }, Rect::new(r.x + s + SPLIT, r.y, total - s - SPLIT, r.h))
        };
        cx.place_in(a, first);
        cx.place_in(b, second);
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let (Some(h), t) = (self.handle(cx), cx.theme()) else { return };
        let hot = self.grab.is_some() || cx.state().hovered;
        let size = if V { vec2(32.0, 4.0) } else { vec2(4.0, 32.0) };
        let hot = cx.smooth("hot", if hot { 1.0 } else { 0.0 });
        let color = t.palette.edge.mix(t.palette.accent, hot);
        p.rounded(h.centered(size), [t.radius.min(2.0); 4], color, color, 0.0);
    }

    fn event(&mut self, cx: &mut Cx, e: &Event) -> bool {
        let along = |p: Vec2| if V { p.y - cx.rect().y } else { p.x - cx.rect().x };
        match e {
            Event::Press { pos, .. } => {
                let Some(h) = self.handle(cx).filter(|h| h.contains(*pos)) else { return false };
                let at = if V { h.y - cx.rect().y } else { h.x - cx.rect().x };
                self.grab = Some(along(*pos) - at);
                cx.redraw();
                true
            }
            Event::Move { pos } => {
                if let Some(g) = self.grab {
                    self.split = (along(*pos) - g).max(0.0);
                    cx.emit(Self::DRAGGED, self.split);
                    cx.relayout();
                }
                true
            }
            Event::Release { .. } => {
                // Remember where the handle really ended up, not how far the pointer overshot.
                if let Some(h) = self.handle(cx) {
                    self.split = if V { h.y - cx.rect().y } else { h.x - cx.rect().x };
                }
                self.grab = None;
                cx.redraw();
                true
            }
            _ => false,
        }
    }

    fn cursor(&self, _: &Cx, _: Vec2) -> Cursor {
        if V { Cursor::ResizeV } else { Cursor::ResizeH }
    }
}

/// Scrolls one child that is taller than itself, or wider with `horizontal`.
#[derive(Clone, Copy, Debug)]
pub struct ScrollContainer {
    vertical: bool,
    horizontal: bool,
    down: Scroll,
    across: Scroll,
    content: Vec2,
}

impl Default for ScrollContainer {
    fn default() -> Self {
        ScrollContainer {
            vertical: true,
            horizontal: false,
            down: Scroll::default(),
            across: Scroll::sideways(),
            content: Vec2::ZERO,
        }
    }
}

impl ScrollContainer {
    pub fn new() -> Self {
        Self::default()
    }

    settings! {
        /// Whether it scrolls up and down. If not, it is as high as its child needs.
        vertical: bool, set_vertical, get_vertical;
        /// Whether it scrolls sideways. If not, it is as wide as its child needs.
        horizontal: bool, set_horizontal, get_horizontal;
    }

    /// How far the content is scrolled, in pixels from the top.
    pub fn offset(&self) -> f32 {
        self.down.offset
    }

    /// How far the content is scrolled, in pixels from the left.
    pub fn offset_x(&self) -> f32 {
        self.across.offset
    }

    /// Scrolls to a position. It is kept within the content at the next layout.
    pub fn scroll_to(&mut self, offset: f32) {
        self.down.offset = offset;
    }

    /// Like [`ScrollContainer::scroll_to`], but sideways.
    pub fn scroll_to_x(&mut self, offset: f32) {
        self.across.offset = offset;
    }

    /// Room for the bars, along the right and the bottom edge.
    fn bars(&self) -> Vec2 {
        vec2(if self.vertical { BAR } else { 0.0 }, if self.horizontal { BAR } else { 0.0 })
    }
}

impl Widget for ScrollContainer {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        let (min, bars) = (cx.largest_min() + self.bars(), vec2(40.0, 40.0));
        vec2(if self.horizontal { bars.x } else { min.x }, if self.vertical { bars.y } else { min.y })
    }

    fn arrange(&mut self, cx: &mut Cx) {
        let r = cx.rect();
        let view = r.size() - self.bars();
        self.content = cx.largest_min();
        self.down.clamp(view.y, if self.vertical { self.content.y } else { 0.0 });
        self.across.clamp(view.x, if self.horizontal { self.content.x } else { 0.0 });
        let pos = r.pos() - vec2(self.across.offset, self.down.offset);
        for c in cx.children() {
            let min = cx.min_of(c);
            let w = if self.horizontal { min.x.max(view.x) } else { view.x };
            cx.place(c, Rect::at(pos, vec2(w, min.y.max(view.y))));
        }
    }

    fn draw_over(&mut self, cx: &mut Cx, p: &mut Painter) {
        let (r, bars) = (cx.rect(), self.bars());
        if self.vertical {
            self.down.draw(cx, p, Rect { h: r.h - bars.y, ..r }, self.content.y);
        }
        if self.horizontal {
            self.across.draw(cx, p, Rect { w: r.w - bars.x, ..r }, self.content.x);
        }
    }

    fn event(&mut self, cx: &mut Cx, e: &Event) -> bool {
        let (r, bars) = (cx.rect(), self.bars());
        if let Event::Reveal(target) = e {
            let view = r.size() - bars;
            let from = target.pos() - r.pos() + vec2(self.across.offset, self.down.offset);
            if self.vertical {
                self.down.show(from.y - 4.0, from.y + target.h + 4.0, view.y);
            }
            if self.horizontal {
                self.across.show(from.x - 4.0, from.x + target.w + 4.0, view.x);
            }
            cx.relayout();
            return true;
        }
        let mut e = e.clone();
        if let Event::Wheel { delta, mods } = &mut e
            && mods.shift
            && self.horizontal
            && delta.x == 0.0
        {
            *delta = vec2(delta.y, 0.0);
        }
        // Both always hear about it, since a bar also has to notice when the pointer leaves it.
        let down = self.vertical && self.down.event(cx, &e, Rect { h: r.h - bars.y, ..r }, self.content.y);
        let across = self.horizontal && self.across.event(cx, &e, Rect { w: r.w - bars.x, ..r }, self.content.x);
        down || across
    }

    fn clips(&self) -> bool {
        true
    }
}

/// Shows one child at a time, picked by a row of tabs. Each tab is titled after its child's `name`.
#[derive(Clone, Copy, Debug, Default)]
pub struct TabContainer {
    current: usize,
    hot: Option<usize>,
}

impl TabContainer {
    /// Sent with the index of the new tab when the user switches.
    pub const TAB_CHANGED: Signal<TabContainer, usize> = Signal::new("tab_changed");

    pub fn new() -> Self {
        Self::default()
    }

    settings! { current: usize, set_current, get_current; }

    /// The visible children's titles and tab rectangles.
    fn tabs(&self, cx: &mut Cx) -> Vec<(String, Rect)> {
        let (r, h, s) = (cx.rect(), cx.theme().control_height, cx.style(Part::Tab, State::default()));
        let mut x = r.x;
        let titles: Vec<_> = cx.children().into_iter().map(|c| cx.child_props(c).name.clone()).collect();
        titles
            .into_iter()
            .map(|t| {
                let w = cx.shape(&t, &s, None).size().x + 28.0;
                let tab = Rect::new(x, r.y, w, h);
                x += w;
                (t, tab)
            })
            .collect()
    }

    fn switch(&mut self, cx: &mut Cx, to: usize) {
        if to != self.current {
            self.current = to;
            cx.emit(Self::TAB_CHANGED, to);
            cx.relayout();
        }
    }
}

impl Widget for TabContainer {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        let kids = cx.children();
        self.current = self.current.min(kids.len().saturating_sub(1));
        let content = kids.get(self.current).map_or(Vec2::ZERO, |c| cx.min_of(*c));
        let head = self.tabs(cx).iter().map(|t| t.1.w).sum();
        vec2(content.x.max(head), content.y + cx.theme().control_height + cx.theme().gap)
    }

    fn arrange(&mut self, cx: &mut Cx) {
        if let Some(c) = cx.children().get(self.current) {
            let (r, head) = (cx.rect(), cx.theme().control_height + cx.theme().gap);
            cx.place_in(*c, Rect::new(r.x, r.y + head, r.w, r.h - head));
        }
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let (r, t, st) = (cx.rect(), cx.theme(), cx.state());
        let line = t.border.max(1.0);
        let under = cx.style(Part::Tab, State::default()).border;
        let under = if under.a > 0 { under } else { t.palette.edge };
        p.fill(Rect::new(r.x, r.y + t.control_height - line, r.w, line), under);
        for (i, (title, tab)) in self.tabs(cx).into_iter().enumerate() {
            let on = i == self.current;
            let s = cx.style(Part::Tab, State { on, hovered: st.hovered && self.hot == Some(i), ..st });
            let s = cx.smooth_style_at("tab", i, s);
            cx.draw_text(p, &title, tab, &s, Align::Center);
            let mark = line + 1.0;
            if s.border != under {
                p.fill(Rect::new(tab.x, tab.bottom() - mark, tab.w, mark), s.border);
            }
        }
    }

    fn draw_over(&mut self, cx: &mut Cx, p: &mut Painter) {
        if cx.has_focus() && cx.ui.keyboard_focus() {
            let t = cx.theme();
            if let Some((_, tab)) = self.tabs(cx).get(self.current) {
                p.rounded(
                    tab.inset_xy(2.0, 3.0),
                    [t.radius.min(4.0); 4],
                    crate::Color::TRANSPARENT,
                    t.palette.accent,
                    2.0,
                );
            }
        }
    }

    fn event(&mut self, cx: &mut Cx, e: &Event) -> bool {
        match e {
            Event::Press { pos, .. } => {
                let Some(i) = self.tabs(cx).iter().position(|t| t.1.contains(*pos)) else { return false };
                self.switch(cx, i);
                true
            }
            Event::Move { pos } => {
                let hot = self.tabs(cx).iter().position(|t| t.1.contains(*pos));
                if hot != self.hot {
                    self.hot = hot;
                    cx.redraw();
                }
                true
            }
            Event::Key(k) if cx.has_focus() && matches!(k.key, Key::Left | Key::Right) => {
                let n = cx.children().len();
                let to = if k.key == Key::Left {
                    self.current.saturating_sub(1)
                } else {
                    (self.current + 1).min(n.saturating_sub(1))
                };
                self.switch(cx, to);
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

    fn cursor(&self, _: &Cx, _: Vec2) -> Cursor {
        if self.hot.is_some() { Cursor::Hand } else { Cursor::Arrow }
    }
}
