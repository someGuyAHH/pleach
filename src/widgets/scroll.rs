//! The vertical scroll bar shared by lists, text areas and scroll containers.

use crate::{
    cx::Cx,
    draw::Painter,
    geom::{Rect, Vec2},
    theme::{Part, State},
    widget::Event,
};

/// Room a scroll bar takes along the right edge.
pub(crate) const BAR: f32 = 14.0;

/// Scroll position of some content taller than its view.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Scroll {
    pub offset: f32,
    /// Distance from the top of the thumb to the pointer while dragging.
    grab: Option<f32>,
    hovered: bool,
}

impl Scroll {
    /// Keeps the offset within range after the view or the content changed.
    pub fn clamp(&mut self, view: f32, content: f32) {
        self.offset = self.offset.clamp(0.0, (content - view).max(0.0));
    }

    /// Scrolls as little as possible to show the span from `top` to `bottom`.
    pub fn show(&mut self, top: f32, bottom: f32, view: f32) {
        if top < self.offset {
            self.offset = top;
        } else if bottom > self.offset + view {
            self.offset = bottom - view;
        }
    }

    fn track(view: Rect) -> Rect {
        Rect::new(view.right() - BAR + 3.0, view.y + 3.0, BAR - 6.0, view.h - 6.0)
    }

    fn thumb(&self, view: Rect, content: f32) -> Option<Rect> {
        if content <= view.h + 0.5 {
            return None;
        }
        let track = Self::track(view);
        let h = (track.h * view.h / content).max(24.0).min(track.h);
        let y = track.y + (track.h - h) * self.offset / (content - view.h);
        Some(Rect::new(track.x, y, track.w, h))
    }

    pub fn draw(&self, cx: &mut Cx, p: &mut Painter, view: Rect, content: f32) {
        if let Some(thumb) = self.thumb(view, content) {
            let st = State { hovered: self.hovered, pressed: self.grab.is_some(), ..State::default() };
            let s = cx.theme().style(Part::ScrollThumb, "", st);
            let s = cx.smooth_style("scroll", s);
            p.rounded(thumb, [s.radius.min(thumb.w / 2.0); 4], s.fill, s.border, s.border_width);
        }
    }

    /// Handles wheel and thumb events. Returns whether the event was used.
    pub fn event(&mut self, cx: &mut Cx, e: &Event, view: Rect, content: f32) -> bool {
        let thumb = self.thumb(view, content);
        let before = self.offset;
        let used = match (e, thumb) {
            (Event::Wheel { delta, .. }, _) => {
                self.offset += delta.y;
                self.clamp(view.h, content);
                self.offset != before
            }
            (Event::Press { pos, .. }, Some(t)) if pos.x >= view.right() - BAR && view.contains(*pos) => {
                let grab = if t.contains(Vec2::new(t.x, pos.y)) { pos.y - t.y } else { t.h / 2.0 };
                self.grab = Some(grab);
                self.drag(pos.y, view, content, t.h);
                cx.redraw();
                true
            }
            (Event::Move { pos }, Some(t)) => {
                let over = pos.x >= view.right() - BAR && view.contains(*pos);
                if over != self.hovered {
                    self.hovered = over;
                    cx.redraw();
                }
                if self.grab.is_some() {
                    self.drag(pos.y, view, content, t.h);
                }
                self.grab.is_some()
            }
            (Event::Leave, _) => {
                self.hovered = false;
                false
            }
            (Event::Release { .. }, _) => {
                cx.redraw();
                self.grab.take().is_some()
            }
            _ => false,
        };
        if self.offset != before {
            cx.relayout();
        }
        used
    }

    fn drag(&mut self, y: f32, view: Rect, content: f32, thumb: f32) {
        let track = Self::track(view);
        let room = (track.h - thumb).max(1.0);
        let at = (y - self.grab.unwrap_or(0.0) - track.y) / room;
        self.offset = at * (content - view.h);
        self.clamp(view.h, content);
    }
}
