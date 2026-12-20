//! The view of the tree that a widget gets while it is being measured, drawn or sent an event.

use std::rc::Rc;

use crate::{
    draw::Painter,
    geom::{Rect, Vec2, vec2},
    layout::{self, Align},
    motion::Value,
    scene::IntoNode,
    signal::Signal,
    text::{Font, TextLayout},
    theme::{Part, State, Style, Theme},
    ui::Ui,
    widget::{Handle, NodeId, Props, Widget},
};

/// Passed to every [`Widget`] method.
pub struct Cx<'a> {
    pub ui: &'a mut Ui,
    pub(crate) id: NodeId,
}

impl Cx<'_> {
    pub fn id(&self) -> NodeId {
        self.id
    }

    /// This node as a typed handle, for connecting signals from inside a widget.
    pub fn handle<T: Widget>(&self) -> Handle<T> {
        Handle::new(self.id)
    }

    pub fn props(&self) -> &Props {
        self.ui.props(self.id)
    }

    /// This node's rectangle in window coordinates.
    pub fn rect(&self) -> Rect {
        self.ui.rect(self.id)
    }

    pub fn theme(&self) -> Rc<Theme> {
        self.ui.theme_of(self.id)
    }

    /// Whether the pointer, focus and `disabled` affect this node. Set `pressed` and `on` yourself.
    pub fn state(&self) -> State {
        State {
            hovered: self.ui.hovered == Some(self.id) && self.ui.is_enabled(self.id),
            focused: self.has_focus(),
            disabled: !self.ui.is_enabled(self.id),
            ..State::default()
        }
    }

    pub fn has_focus(&self) -> bool {
        self.ui.focused == Some(self.id)
    }

    /// The theme's style for a part, with this node's variation and overrides.
    pub fn style(&self, part: Part, state: State) -> Style {
        let props = self.props();
        let mut s = self.theme().style(part, &props.variation, state);
        props.style.apply(&mut s);
        s
    }

    /// Follows `target` over the theme's [`transition`](Theme::transition), and returns where it has
    /// got to. For use in [`Widget::draw`], with a different `key` for everything the widget moves.
    ///
    /// The first frame starts at the target, and so does a node that was hidden before.
    pub fn smooth(&mut self, key: &'static str, target: f32) -> f32 {
        match self.ui.smooth(self.id, (key, 0), Value::Number(target)) {
            Value::Number(n) => n,
            Value::Style(_) => target,
        }
    }

    /// Like [`Cx::smooth`], for the colours and measures of a style.
    pub fn smooth_style(&mut self, key: &'static str, target: Style) -> Style {
        self.smooth_style_at(key, 0, target)
    }

    /// For widgets with several parts of the same kind.
    pub(crate) fn smooth_style_at(&mut self, key: &'static str, index: usize, target: Style) -> Style {
        match self.ui.smooth(self.id, (key, index), Value::Style(target)) {
            Value::Style(s) => s,
            Value::Number(_) => unreachable!("`{key}` is used for a number as well"),
        }
    }

    /// Shapes text in the font of `style`.
    pub fn shape(&mut self, text: &str, style: &Style, wrap: Option<f32>) -> Rc<TextLayout> {
        let font = self.theme().font_for(style);
        self.shape_font(text, &font, wrap)
    }

    pub fn shape_font(&mut self, text: &str, font: &Font, wrap: Option<f32>) -> Rc<TextLayout> {
        self.ui.text.layout(text, font, wrap)
    }

    /// Draws one line of text, centred vertically in `rect`. If it is too long, it ends in "…".
    pub fn draw_text(&mut self, p: &mut Painter, text: &str, rect: Rect, style: &Style, align: Align) {
        if text.is_empty() {
            return;
        }
        let font = self.theme().font_for(style);
        let t = self.ui.text.elide(text, &font, rect.w);
        let size = t.size();
        let align = if size.x > rect.w { Align::Start } else { align };
        let (x, _) = align.resolve(rect.x, rect.w, size.x);
        let pos = vec2(x, rect.y + (rect.h - size.y) / 2.0);
        p.clipped(Rect::new(rect.x, rect.y - 4.0, rect.w, rect.h + 8.0), |p| p.text(&t, pos, style.text));
    }

    // Children and layout.

    /// The visible children, in order.
    pub fn children(&self) -> Vec<NodeId> {
        self.ui.children(self.id).iter().copied().filter(|c| self.ui.props(*c).visible).collect()
    }

    pub fn child_props(&self, child: NodeId) -> &Props {
        self.ui.props(child)
    }

    pub fn min_of(&mut self, child: NodeId) -> Vec2 {
        self.ui.measure(child)
    }

    /// The largest minimum size among the visible children.
    pub fn largest_min(&mut self) -> Vec2 {
        self.children().into_iter().fold(Vec2::ZERO, |m, c| m.max(self.min_of(c)))
    }

    /// Gives `child` exactly this rectangle, in window coordinates.
    pub fn place(&mut self, child: NodeId, rect: Rect) {
        self.ui.place(child, rect);
    }

    /// Gives `child` a slot and lets its `h` and `v` decide how it sits inside.
    pub fn place_in(&mut self, child: NodeId, slot: Rect) {
        let min = self.min_of(child);
        let p = self.ui.props(child);
        let rect = layout::fit(slot, min, p.h, p.v);
        self.place(child, rect);
    }

    /// Places `child` by its `anchor`, relative to this node.
    pub fn place_anchored(&mut self, child: NodeId) {
        let min = self.min_of(child);
        let p = self.ui.props(child);
        let rect = p.anchor.place(self.rect(), min, p.anchor_margin);
        self.place(child, rect);
    }

    /// The width from the previous layout, for widgets whose height depends on it. Layout runs
    /// again if the node ends up with a different width.
    pub fn expected_width(&mut self, first_guess: f32) -> f32 {
        self.ui.expected_width(self.id, first_guess)
    }

    // Reacting to events.

    /// Sends a signal. Handlers run after the current event is finished.
    pub fn emit<W: Widget, A: Clone + 'static>(&mut self, signal: Signal<W, A>, args: A) {
        self.ui.emit_from(self.id, signal.name, args);
    }

    /// Asks for this frame to be drawn again.
    pub fn redraw(&mut self) {
        self.ui.request_redraw();
    }

    /// Asks for a new layout, and a redraw with it.
    pub fn relayout(&mut self) {
        self.ui.request_layout();
    }

    /// Opens `node` next to `anchor`, on top of everything. It closes on Escape or a click elsewhere.
    pub fn popup<N: IntoNode>(&mut self, anchor: Rect, node: N) -> N::Handle {
        self.ui.open_popup(self.id, anchor, node)
    }

    /// Whether a blinking text caret should be drawn right now.
    pub fn caret_visible(&mut self) -> bool {
        self.ui.caret_visible()
    }
}
