//! Widgets that pick a number.

use std::time::Duration;

use crate::{
    cx::Cx,
    draw::Painter,
    edit::Outcome,
    geom::{Color, Rect, Sides, Vec2, vec2},
    signal::Signal,
    theme::{Part, State, Style},
    ui::{TimerId, Ui},
    widget::{Cursor, Event, Handle, Key, MouseButton, Widget},
    widgets::{settings, text_field::Field},
};

/// A number with limits. They are applied when the value is read, so the order of setting them does not matter.
#[derive(Clone, Copy, Debug)]
struct Range {
    value: f32,
    min: f32,
    max: f32,
    step: f32,
}

impl Default for Range {
    fn default() -> Self {
        Range { value: 0.0, min: 0.0, max: 100.0, step: 1.0 }
    }
}

impl Range {
    fn fit(&self, v: f32) -> f32 {
        let v = if self.step > 0.0 { self.min + ((v - self.min) / self.step).round() * self.step } else { v };
        // `max` wins if the limits are the wrong way round, instead of panicking like `clamp`.
        v.max(self.min).min(self.max)
    }

    fn get(&self) -> f32 {
        self.fit(self.value)
    }

    fn fraction(&self) -> f32 {
        if self.max > self.min { (self.get() - self.min) / (self.max - self.min) } else { 0.0 }
    }

    /// Returns whether the value really changed.
    fn change(&mut self, v: f32) -> bool {
        let (old, new) = (self.get(), self.fit(v));
        self.value = new;
        old != new
    }

    /// How far an arrow key moves.
    fn nudge(&self) -> f32 {
        if self.step > 0.0 { self.step } else { (self.max - self.min) / 100.0 }
    }

    fn text(&self) -> String {
        let decimals =
            if self.step <= 0.0 { 2 } else { (0..4).find(|d| is_whole(self.step * 10f32.powi(*d))).unwrap_or(4) };
        format!("{:.*}", decimals as usize, self.get())
    }
}

fn is_whole(v: f32) -> bool {
    (v - v.round()).abs() < 1e-3
}

/// The settings sliders and spin boxes share.
macro_rules! range_settings {
    () => {
        pub fn value(mut self, v: f32) -> Self {
            self.set_value(v);
            self
        }

        /// The value, rounded to `step` and kept between `min` and `max`.
        pub fn get_value(&self) -> f32 {
            self.range.get()
        }

        pub fn min(mut self, v: f32) -> Self {
            self.range.min = v;
            self
        }

        pub fn max(mut self, v: f32) -> Self {
            self.range.max = v;
            self
        }

        /// Distance between allowed values. Zero allows any.
        pub fn step(mut self, v: f32) -> Self {
            self.range.step = v;
            self
        }

        pub fn set_limits(&mut self, min: f32, max: f32) {
            (self.range.min, self.range.max) = (min, max);
        }
    };
}

/// A handle on a track. Use [`HSlider`] or [`VSlider`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Slider<const VERTICAL: bool> {
    range: Range,
    /// Distance between the pointer and the middle of the handle while dragging.
    grab: Option<f32>,
    secondary: Option<(f32, f32)>,
}

pub type HSlider = Slider<false>;
/// Grows upwards.
pub type VSlider = Slider<true>;

const THUMB: Vec2 = vec2(14.0, 20.0);

impl<const V: bool> Slider<V> {
    /// Sent with the new value while the user moves the handle.
    pub const VALUE_CHANGED: Signal<Self, f32> = Signal::new("value_changed");
    /// Sent when the user takes hold of the handle or presses the track, with the value before that.
    pub const DRAG_STARTED: Signal<Self, f32> = Signal::new("drag_started");
    /// Sent with the final value when the user lets go, whether or not it changed.
    pub const DRAG_ENDED: Signal<Self, f32> = Signal::new("drag_ended");

    pub fn new(min: f32, max: f32, value: f32) -> Self {
        Slider { range: Range { value, min, max, step: 1.0 }, grab: None, secondary: None }
    }

    range_settings!();

    /// Does not send [`Slider::VALUE_CHANGED`], and does nothing while the user drags the handle.
    pub fn set_value(&mut self, v: f32) {
        if self.grab.is_none() {
            self.range.value = v;
        }
    }

    /// Whether the user holds the handle right now.
    pub fn is_dragging(&self) -> bool {
        self.grab.is_some()
    }

    settings! {
        /// A second, fainter range behind the value, from one number to another. For example how
        /// much of a video has been loaded.
        secondary: Option<(f32, f32)>, set_secondary, get_secondary;
    }

    /// The middle of the handle at a value, along the track.
    fn along(&self, r: Rect, v: f32) -> f32 {
        let f = Range { value: v, step: 0.0, ..self.range }.fraction();
        if V { r.y + THUMB.x / 2.0 + (r.h - THUMB.x) * (1.0 - f) } else { r.x + THUMB.x / 2.0 + (r.w - THUMB.x) * f }
    }

    fn thumb(&self, r: Rect) -> Rect {
        let f = self.range.fraction();
        if V {
            Rect::new(r.center().x - THUMB.y / 2.0, r.y + (r.h - THUMB.x) * (1.0 - f), THUMB.y, THUMB.x)
        } else {
            Rect::new(r.x + (r.w - THUMB.x) * f, r.center().y - THUMB.y / 2.0, THUMB.x, THUMB.y)
        }
    }

    /// Leaves out the padding, which is for a slider that lies down.
    fn shrunk(r: Rect, by: Sides) -> Rect {
        r.inset_by(if V { Sides::new(by.top, by.right, by.bottom, by.left) } else { by })
    }

    fn change(&mut self, cx: &mut Cx, v: f32) {
        if self.range.change(v) {
            cx.emit(Self::VALUE_CHANGED, self.range.get());
            cx.redraw();
        }
    }

    fn drag_to(&mut self, cx: &mut Cx, pos: Vec2) {
        let (r, g) = (cx.rect(), self.grab.unwrap_or(0.0));
        let f = if V {
            1.0 - (pos.y - g - r.y - THUMB.x / 2.0) / (r.h - THUMB.x).max(1.0)
        } else {
            (pos.x - g - r.x - THUMB.x / 2.0) / (r.w - THUMB.x).max(1.0)
        };
        self.change(cx, self.range.min + f.clamp(0.0, 1.0) * (self.range.max - self.range.min));
    }
}

impl<const V: bool> Widget for Slider<V> {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        let across = (cx.theme().control_height - 6.0).max(22.0);
        if V { vec2(across, 90.0) } else { vec2(90.0, across) }
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let (r, st) = (cx.rect(), cx.state());
        let groove = cx.style(Part::Groove, st);
        let thumb = self.thumb(r).snapped(cx.ui.scale());
        let track = r.centered(if V { vec2(6.0, r.h) } else { vec2(r.w, 6.0) });
        let track = Self::shrunk(track, groove.padding).snapped(cx.ui.scale());
        let (round, c) = (groove.radius, thumb.center());
        let done =
            if V { Rect::new(track.x, c.y, track.w, track.bottom() - c.y) } else { Rect { w: c.x - track.x, ..track } };
        p.style(track, &groove);
        if let Some((from, to)) = self.secondary.filter(|(from, to)| from < to) {
            let (a, b) = (self.along(r, from), self.along(r, to));
            let part = if V { Rect { y: b, h: a - b, ..track } } else { Rect { x: a, w: b - a, ..track } }
                .snapped(cx.ui.scale());
            p.rounded(part, round.into(), cx.style(Part::Progress, st).fill.fade(0.4), Color::TRANSPARENT, 0.0);
        }
        let bar = cx.style(Part::Progress, st);
        p.style(done, &Style { radius: round, ..bar });
        let s = cx.style(Part::Thumb, State { pressed: self.grab.is_some(), ..st });
        let mut s = cx.smooth_style("thumb", s);
        s.radius = s.radius.at_most(7.0);
        p.style(Self::shrunk(thumb, s.padding), &s);
    }

    fn event(&mut self, cx: &mut Cx, e: &Event) -> bool {
        match e {
            Event::Press { pos, button: MouseButton::Left, .. } => {
                let thumb = self.thumb(cx.rect());
                let off = *pos - thumb.center();
                cx.emit(Self::DRAG_STARTED, self.range.get());
                // Grabbing the handle keeps it under the pointer; pressing the track jumps there.
                self.grab = Some(if !thumb.contains(*pos) {
                    0.0
                } else if V {
                    off.y
                } else {
                    off.x
                });
                self.drag_to(cx, *pos);
                cx.redraw();
                true
            }
            Event::Move { pos } => {
                if self.grab.is_some() {
                    self.drag_to(cx, *pos);
                }
                true
            }
            Event::Release { .. } => {
                if self.grab.take().is_some() {
                    cx.emit(Self::DRAG_ENDED, self.range.get());
                }
                cx.redraw();
                true
            }
            Event::Key(k) => {
                let (r, v) = (self.range, self.range.get());
                let to = match k.key {
                    Key::Left | Key::Down => v - r.nudge(),
                    Key::Right | Key::Up => v + r.nudge(),
                    Key::PageDown => v - (r.max - r.min) / 10.0,
                    Key::PageUp => v + (r.max - r.min) / 10.0,
                    Key::Home => r.min,
                    Key::End => r.max,
                    _ => return false,
                };
                self.change(cx, to);
                true
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn cursor(&self, _: &Cx, _: Vec2) -> Cursor {
        Cursor::Hand
    }
}

/// A number field with buttons to step it down and up.
#[derive(Clone, Debug)]
pub struct SpinBox {
    range: Range,
    field: Field,
    /// The button under the pointer, and the one being held: -1 or 1.
    hot: Option<i8>,
    held: Option<(i8, TimerId)>,
}

impl Default for SpinBox {
    fn default() -> Self {
        SpinBox::new(0.0, 100.0, 0.0)
    }
}

const STEP_W: f32 = 28.0;

impl SpinBox {
    /// Sent with the new value when the user steps, or finishes typing with Enter or by leaving the field.
    pub const VALUE_CHANGED: Signal<SpinBox, f32> = Signal::new("value_changed");

    pub fn new(min: f32, max: f32, value: f32) -> Self {
        let mut s =
            SpinBox { range: Range { value, min, max, step: 1.0 }, field: Field::default(), hot: None, held: None };
        s.show();
        s
    }

    range_settings!();

    /// Does not send [`SpinBox::VALUE_CHANGED`].
    pub fn set_value(&mut self, v: f32) {
        self.range.value = v;
        self.show();
    }

    fn show(&mut self) {
        self.field.ed.reset(self.range.text());
    }

    /// Down, then up.
    fn buttons(r: Rect, s: &Style) -> [Rect; 2] {
        let i = r.inset_by(s.border_width);
        [2.0, 1.0].map(|n| Rect::new(i.right() - STEP_W * n, i.y, STEP_W, i.h))
    }

    fn button_at(r: Rect, s: &Style, pos: Vec2) -> Option<i8> {
        Self::buttons(r, s).iter().position(|b| b.contains(pos)).map(|i| if i == 0 { -1 } else { 1 })
    }

    fn inner(r: Rect, s: &Style) -> Rect {
        let i = Field::inner(r, s);
        Rect { w: (i.w - STEP_W * 2.0).max(0.0), ..i }
    }

    /// Takes over what was typed, or puts the old number back if it makes no sense.
    fn commit(&mut self, cx: &mut Cx) {
        let typed = self.field.ed.text().trim().replace(',', ".").parse::<f32>().ok().filter(|v| v.is_finite());
        let changed = typed.is_some_and(|v| self.range.change(v));
        self.show();
        if changed {
            cx.emit(Self::VALUE_CHANGED, self.range.get());
        }
        cx.redraw();
    }

    fn step_by(&mut self, n: f32) -> bool {
        let changed = self.range.change(self.range.get() + n * self.range.nudge());
        self.show();
        changed
    }

    /// Steps once, then keeps going for as long as the button is held.
    fn hold(&mut self, cx: &mut Cx, dir: i8) {
        self.commit(cx);
        if self.step_by(dir as f32) {
            cx.emit(Self::VALUE_CHANGED, self.range.get());
        }
        let me: Handle<SpinBox> = cx.handle();
        let delay = cx.ui.after(Duration::from_millis(400), move |ui| {
            let timer = ui.every(Duration::from_millis(60), move |ui| Self::repeat(ui, me));
            if let Some(h) = ui.contains(me).then(|| &mut ui[me].held).and_then(Option::as_mut) {
                h.1 = timer;
            }
        });
        self.held = Some((dir, delay));
    }

    fn repeat(ui: &mut Ui, me: Handle<SpinBox>) -> bool {
        let Some((dir, _)) = ui.contains(me).then(|| ui[me].held).flatten() else { return false };
        if ui[me].step_by(dir as f32) {
            let v = ui[me].range.get();
            ui.emit(me, Self::VALUE_CHANGED, v);
        }
        true
    }
}

impl Widget for SpinBox {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        vec2(118.0, Field::height(cx))
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        // `max` and `step` may have been set after the text was made.
        if !cx.has_focus() && self.field.ed.text() != self.range.text() {
            self.show();
        }
        let (r, st) = (cx.rect(), cx.state());
        let s = cx.style(Part::Field, st);
        p.style(r, &s);
        self.field.draw(cx, p, Self::inner(r, &s), &s, "");
        let t = cx.theme();
        let line = t.border.max(1.0);
        for (b, dir) in Self::buttons(r, &s).into_iter().zip([-1, 1]) {
            let pressed = self.held.is_some_and(|h| h.0 == dir);
            let bs = t.style(Part::Button, "", State { hovered: st.hovered && self.hot == Some(dir), pressed, ..st });
            let bs = cx.smooth_style(if dir == 1 { "up" } else { "down" }, bs);
            let inner = s.radius.inside(s.border_width.right);
            let [_, up, down, _] = if dir == 1 { inner.into() } else { [0.0; 4] };
            p.rounded(b, [0.0, up, down, 0.0], bs.fill, Color::TRANSPARENT, 0.0);
            p.fill(Rect { w: line, ..b }, t.palette.line);
            let c = vec2(b.x + line + (b.w - line) / 2.0, b.center().y);
            p.fill(Rect::at(c - vec2(5.0, 1.0), vec2(10.0, 2.0)).snapped(cx.ui.scale()), bs.text);
            if dir == 1 {
                p.fill(Rect::at(c - vec2(1.0, 5.0), vec2(2.0, 10.0)).snapped(cx.ui.scale()), bs.text);
            }
        }
    }

    fn event(&mut self, cx: &mut Cx, e: &Event) -> bool {
        let (r, s) = (cx.rect(), cx.style(Part::Field, State::default()));
        match e {
            Event::Press { pos, button: MouseButton::Left, .. } => {
                if let Some(dir) = Self::button_at(r, &s, *pos) {
                    self.hold(cx, dir);
                    return true;
                }
            }
            Event::Move { pos } => {
                let hot = Self::button_at(r, &s, *pos);
                if hot != self.hot {
                    self.hot = hot;
                    cx.redraw();
                }
            }
            Event::Release { .. } => {
                if let Some((_, timer)) = self.held.take() {
                    cx.ui.cancel(timer);
                    cx.redraw();
                }
            }
            Event::Blur => self.commit(cx),
            Event::Key(k) => match k.key {
                Key::Up | Key::Down => {
                    self.commit(cx);
                    if self.step_by(if k.key == Key::Up { 1.0 } else { -1.0 }) {
                        cx.emit(Self::VALUE_CHANGED, self.range.get());
                    }
                    return true;
                }
                Key::Enter => {
                    self.commit(cx);
                    self.field.ed.select_all();
                    return true;
                }
                _ => {}
            },
            _ => {}
        }
        self.field.event(cx, e, Self::inner(r, &s), &s, false) != Outcome::Ignored
    }

    fn focusable(&self) -> bool {
        true
    }

    fn focus_ring(&self) -> bool {
        false
    }

    fn cursor(&self, _: &Cx, _: Vec2) -> Cursor {
        if self.hot.is_some() { Cursor::Hand } else { Cursor::Text }
    }

    fn text_caret(&self, cx: &mut Cx) -> Option<Rect> {
        let s = cx.style(Part::Field, State::default());
        Some(self.field.caret_rect(cx, Self::inner(cx.rect(), &s), &s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_apply_whatever_order_they_are_set_in() {
        assert_eq!(HSlider::default().value(1024.0).max(8192.0).step(256.0).get_value(), 1024.0);
        assert_eq!(HSlider::new(0.0, 10.0, 99.0).get_value(), 10.0);
        assert_eq!(HSlider::new(5.0, 10.0, 0.0).get_value(), 5.0);
    }

    #[test]
    fn values_snap_to_steps_counted_from_the_minimum() {
        assert_eq!(HSlider::new(1.0, 10.0, 4.4).step(2.0).get_value(), 5.0);
        assert_eq!(HSlider::new(0.0, 1.0, 0.123).step(0.0).get_value(), 0.123);
    }

    #[test]
    fn spin_box_text_shows_as_many_decimals_as_the_step_needs() {
        let text = |step: f32| Range { value: 1.5, min: 0.0, max: 10.0, step }.text();
        assert_eq!(text(0.5), "1.5");
        assert_eq!(text(0.25), "1.50");
        assert_eq!(text(1.0), "2");
    }
}
