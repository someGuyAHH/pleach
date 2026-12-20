//! How nodes look while they move: opacity, offset and scale, and the tweens that change them.

use std::time::{Duration, Instant};

use crate::{
    geom::{Color, Rect, Vec2, vec2},
    theme::{Shadow, Style},
    ui::Ui,
    widget::NodeId,
};

/// How a node and everything in it is shown, on top of where the layout put it. Changing it never
/// causes a new layout, and [`Ui::rect`] does not notice it. Clicks go to what is seen.
///
/// Set it with [`Ui::set_look`], or let it change over time with [`Ui::tween`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// From 0.0 to 1.0. At 0.0 the node also lets the pointer through. Parts of the node that
    /// overlap show through each other in between.
    pub opacity: f32,
    /// In logical pixels.
    pub offset: Vec2,
    /// Grows and shrinks from the middle of the node.
    pub scale: f32,
}

impl Default for Look {
    /// The node as it is.
    fn default() -> Self {
        Look { opacity: 1.0, offset: Vec2::ZERO, scale: 1.0 }
    }
}

impl Look {
    fn mix(self, o: Look, t: f32) -> Look {
        let m = |a, b| mix(a, b, t);
        Look {
            opacity: m(self.opacity, o.opacity),
            offset: vec2(m(self.offset.x, o.offset.x), m(self.offset.y, o.offset.y)),
            scale: m(self.scale, o.scale),
        }
    }

    pub(crate) fn is_visible(self) -> bool {
        self.opacity > 0.0 && self.scale > 0.0
    }

    /// Where this look puts the points of a node that the layout gave `rect`.
    pub(crate) fn placement(self, rect: Rect) -> Placement {
        Placement { offset: self.offset + rect.center() * (1.0 - self.scale), scale: self.scale }
    }
}

/// Exactly `b` at 1.0.
pub(crate) fn mix(a: f32, b: f32, t: f32) -> f32 {
    if t >= 1.0 { b } else { a + (b - a) * t }
}

/// Scales and then moves points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placement {
    pub offset: Vec2,
    pub scale: f32,
}

impl Placement {
    pub const NONE: Placement = Placement { offset: Vec2::ZERO, scale: 1.0 };

    /// `inner` first, and then this one.
    pub fn around(self, inner: Placement) -> Placement {
        Placement { offset: self.point(inner.offset), scale: self.scale * inner.scale }
    }

    pub fn point(self, p: Vec2) -> Vec2 {
        p * self.scale + self.offset
    }

    pub fn rect(self, r: Rect) -> Rect {
        Rect::at(self.point(r.pos()), r.size() * self.scale)
    }

    pub fn undo(self, p: Vec2) -> Vec2 {
        (p - self.offset) * (1.0 / self.scale)
    }

    pub fn undo_rect(self, r: Rect) -> Rect {
        Rect::at(self.undo(r.pos()), r.size() * (1.0 / self.scale))
    }
}

/// How a tween speeds up and slows down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ease {
    Linear,
    /// Starts slowly. Suits things that leave.
    In,
    /// Ends slowly. Suits things that appear or react to the user.
    #[default]
    Out,
    InOut,
}

impl Ease {
    /// How far a tween is after part `t` of its time. Both go from 0.0 to 1.0.
    pub fn at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::Linear => t,
            Ease::In => t.powi(3),
            Ease::Out => 1.0 - (1.0 - t).powi(3),
            Ease::InOut if t < 0.5 => 4.0 * t.powi(3),
            Ease::InOut => 1.0 - 4.0 * (1.0 - t).powi(3),
        }
    }
}

type Then = Box<dyn FnOnce(&mut Ui)>;

/// A change of a node's [`Look`] over time, for [`Ui::tween`].
pub struct Tween {
    pub(crate) to: Look,
    pub(crate) time: Duration,
    ease: Ease,
    pub(crate) then: Option<Then>,
}

impl Tween {
    pub fn new(to: Look, time: Duration) -> Self {
        Tween { to, time, ease: Ease::default(), then: None }
    }

    pub fn ease(mut self, v: Ease) -> Self {
        self.ease = v;
        self
    }

    /// Runs `f` at the end, unless something else changes the node's look before that.
    pub fn then(mut self, f: impl FnOnce(&mut Ui) + 'static) -> Self {
        self.then = Some(Box::new(f));
        self
    }
}

/// A tween on its way.
pub(crate) struct Running {
    pub node: NodeId,
    pub from: Look,
    /// Set by the first frame, so a slow start does not skip anything.
    pub start: Option<Instant>,
    pub tween: Tween,
}

impl Running {
    /// The look at `now`, and whether that is the end.
    pub fn step(&mut self, now: Instant) -> (Look, bool) {
        let t = progress(*self.start.get_or_insert(now), now, self.tween.time);
        (self.from.mix(self.tween.to, self.tween.ease.at(t)), t >= 1.0)
    }
}

/// How much of `time` has passed, from 0.0 to 1.0.
fn progress(start: Instant, now: Instant, time: Duration) -> f32 {
    if time.is_zero() {
        return 1.0;
    }
    (now.saturating_duration_since(start).as_secs_f32() / time.as_secs_f32()).min(1.0)
}

/// Something a widget draws that follows its target smoothly.
#[derive(Clone, PartialEq)]
#[allow(clippy::large_enum_variant)] // Most of them are styles.
pub(crate) enum Value {
    Number(f32),
    Style(Style),
}

impl Value {
    fn mix(&self, o: &Value, t: f32) -> Value {
        match (self, o) {
            _ if t >= 1.0 => o.clone(),
            (Value::Number(a), Value::Number(b)) => Value::Number(mix(*a, *b, t)),
            (Value::Style(a), Value::Style(b)) => Value::Style(mix_styles(a, b, t)),
            _ => o.clone(),
        }
    }
}

fn mix_styles(a: &Style, b: &Style, t: f32) -> Style {
    let shadow = match (a.shadow, b.shadow) {
        (None, None) => None,
        (a, b) => {
            // One that comes or goes stays in its place and only fades.
            let gone = |s: Shadow| Shadow { color: Color::TRANSPARENT, ..s };
            let (a, b) = (a.or(b.map(gone)).unwrap_or_default(), b.or(a.map(gone)).unwrap_or_default());
            Some(Shadow {
                color: blend(a.color, b.color, t),
                offset: a.offset + (b.offset - a.offset) * t,
                blur: mix(a.blur, b.blur, t),
                spread: mix(a.spread, b.spread, t),
            })
        }
    };
    let material = match (&a.material, &b.material) {
        (Some(a), Some(b)) => Some(a.mix(b, t)),
        _ => b.material.clone(),
    };
    let gradient = match (a.gradient, b.gradient) {
        (None, None) => None,
        (x, y) => Some(blend(x.unwrap_or(a.fill), y.unwrap_or(b.fill), t)),
    };
    Style {
        fill: blend(a.fill, b.fill, t),
        border: blend(a.border, b.border, t),
        gradient,
        border_width: a.border_width.mix(b.border_width, t),
        radius: a.radius.mix(b.radius, t),
        padding: b.padding,
        lip: mix(a.lip, b.lip, t),
        shadow,
        material,
        text: blend(a.text, b.text, t),
        // Letters of another size would move everything around them.
        bold: b.bold,
        font_size: b.font_size,
    }
}

/// Like [`Color::mix`], but a colour that cannot be seen does not tint the other one.
fn blend(a: Color, b: Color, t: f32) -> Color {
    match (a.a, b.a) {
        (0, _) => b.fade(t),
        (_, 0) => a.fade(1.0 - t),
        _ => a.mix(b, t),
    }
}

/// What [`Cx::smooth`](crate::Cx::smooth) remembers between frames.
pub(crate) struct Smooth {
    pub key: (&'static str, usize),
    from: Value,
    to: Value,
    /// While it is on its way.
    start: Option<Instant>,
    /// When it was last drawn.
    frame: u64,
}

impl Smooth {
    pub fn new(key: (&'static str, usize), to: Value) -> Self {
        Smooth { key, from: to.clone(), to, start: None, frame: 0 }
    }

    /// The value to draw, and whether it is still moving. Jumps if it was not drawn in the last frame.
    pub fn step(&mut self, to: Value, now: Instant, time: Duration, frame: u64) -> (Value, bool) {
        if std::mem::replace(&mut self.frame, frame) + 1 < frame {
            (self.from, self.to, self.start) = (to.clone(), to.clone(), None);
        }
        let at = |s: &Self| s.start.map_or(1.0, |start| Ease::Out.at(progress(start, now, time)));
        if to != self.to {
            (self.from, self.to, self.start) = (self.from.mix(&self.to, at(self)), to.clone(), Some(now));
        }
        let t = at(self);
        if t >= 1.0 {
            self.start = None;
        }
        (self.from.mix(&to, t), self.start.is_some())
    }
}

type FrameFn = Box<dyn FnMut(&mut Ui, Duration) -> bool>;

/// An [`Ui::on_frame`] handler and when it last ran.
pub(crate) struct OnFrame {
    pub run: FrameFn,
    pub last: Option<Instant>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_fades_in_without_a_dark_tint() {
        let half = blend(Color::TRANSPARENT, Color::WHITE, 0.5);
        assert_eq!((half.r, half.a), (255, 128));
        assert_eq!(blend(Color::WHITE, Color::TRANSPARENT, 0.5), half);
    }

    #[test]
    fn placements_nest_and_can_be_undone() {
        let outer = Look { offset: vec2(10.0, 20.0), ..Look::default() }.placement(Rect::new(0.0, 0.0, 50.0, 50.0));
        let inner = Look { scale: 2.0, ..Look::default() }.placement(Rect::new(10.0, 10.0, 20.0, 20.0));
        let both = outer.around(inner);
        assert_eq!(both.point(vec2(20.0, 20.0)), vec2(30.0, 40.0), "the middle only moves");
        assert_eq!(both.point(vec2(10.0, 10.0)), vec2(10.0, 20.0));
        assert_eq!(both.undo(both.point(vec2(3.0, 7.0))), vec2(3.0, 7.0));
        let r = Rect::new(1.0, 2.0, 3.0, 4.0);
        assert_eq!(both.undo_rect(both.rect(r)), r);
    }
}
