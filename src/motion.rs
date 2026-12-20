//! How nodes look while they move: opacity, offset and scale, and the tweens that change them.

use std::time::{Duration, Instant};

use crate::{
    geom::{Rect, Vec2, vec2},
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
