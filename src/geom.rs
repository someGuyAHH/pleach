//! Points, rectangles and colours. All lengths are logical pixels.

use std::ops::{Add, AddAssign, Mul, Neg, Sub};

/// A point or a size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

/// Shorthand for [`Vec2::new`].
pub const fn vec2(x: f32, y: f32) -> Vec2 {
    Vec2 { x, y }
}

impl Vec2 {
    pub const ZERO: Vec2 = vec2(0.0, 0.0);

    pub const fn new(x: f32, y: f32) -> Self {
        vec2(x, y)
    }

    pub fn max(self, o: Vec2) -> Vec2 {
        vec2(self.x.max(o.x), self.y.max(o.y))
    }

    pub fn min(self, o: Vec2) -> Vec2 {
        vec2(self.x.min(o.x), self.y.min(o.y))
    }
}

impl From<(f32, f32)> for Vec2 {
    fn from((x, y): (f32, f32)) -> Self {
        vec2(x, y)
    }
}

impl From<(i32, i32)> for Vec2 {
    fn from((x, y): (i32, i32)) -> Self {
        vec2(x as f32, y as f32)
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        vec2(self.x + o.x, self.y + o.y)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, o: Vec2) {
        *self = *self + o;
    }
}

impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        vec2(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, s: f32) -> Vec2 {
        vec2(self.x * s, self.y * s)
    }
}

impl Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Vec2 {
        vec2(-self.x, -self.y)
    }
}

/// An axis-aligned rectangle: top-left corner plus size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const ZERO: Rect = Rect::new(0.0, 0.0, 0.0, 0.0);

    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }

    pub fn at(pos: Vec2, size: Vec2) -> Self {
        Rect::new(pos.x, pos.y, size.x, size.y)
    }

    pub fn pos(self) -> Vec2 {
        vec2(self.x, self.y)
    }

    pub fn size(self) -> Vec2 {
        vec2(self.w, self.h)
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn center(self) -> Vec2 {
        vec2(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn contains(self, p: Vec2) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.right() && p.y < self.bottom()
    }

    /// Shrinks every side by `d`. Never goes below zero size.
    pub fn inset(self, d: f32) -> Rect {
        self.inset_xy(d, d)
    }

    pub fn inset_xy(self, dx: f32, dy: f32) -> Rect {
        Rect::new(self.x + dx, self.y + dy, (self.w - dx * 2.0).max(0.0), (self.h - dy * 2.0).max(0.0))
    }

    /// Takes something off every side. Never goes below zero size.
    pub fn inset_by(self, s: Sides) -> Rect {
        let (w, h) = (self.w - s.width(), self.h - s.height());
        Rect::new(self.x + s.left, self.y + s.top, w.max(0.0), h.max(0.0))
    }

    pub fn translate(self, d: Vec2) -> Rect {
        Rect::new(self.x + d.x, self.y + d.y, self.w, self.h)
    }

    pub fn intersect(self, o: Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        Rect::new(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0))
    }

    /// A rectangle of `size` centred inside this one.
    pub fn centered(self, size: Vec2) -> Rect {
        Rect::at(self.pos() + (self.size() - size) * 0.5, size)
    }

    /// Rounds the edges (not the size) to whole physical pixels, so neighbours still touch.
    pub(crate) fn snapped(self, scale: f32) -> Rect {
        let r = |v: f32| (v * scale).round() / scale;
        let (x, y) = (r(self.x), r(self.y));
        Rect::new(x, y, r(self.right()) - x, r(self.bottom()) - y)
    }
}

/// A length for each side of a rectangle. `4.0.into()` sets all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Sides {
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Sides { left, top, right, bottom }
    }

    pub const fn all(v: f32) -> Self {
        Sides::new(v, v, v, v)
    }

    /// `x` for the left and right, `y` for the top and bottom.
    pub const fn xy(x: f32, y: f32) -> Self {
        Sides::new(x, y, x, y)
    }

    /// Left and right together.
    pub fn width(self) -> f32 {
        self.left + self.right
    }

    /// Top and bottom together.
    pub fn height(self) -> f32 {
        self.top + self.bottom
    }

    pub fn size(self) -> Vec2 {
        vec2(self.width(), self.height())
    }

    pub(crate) fn map(self, f: impl Fn(f32) -> f32) -> Self {
        Sides::new(f(self.left), f(self.top), f(self.right), f(self.bottom))
    }

    pub(crate) fn mix(self, o: Self, t: f32) -> Self {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Sides::new(m(self.left, o.left), m(self.top, o.top), m(self.right, o.right), m(self.bottom, o.bottom))
    }
}

impl From<f32> for Sides {
    fn from(v: f32) -> Self {
        Sides::all(v)
    }
}

impl Add for Sides {
    type Output = Sides;
    fn add(self, o: Sides) -> Sides {
        Sides::new(self.left + o.left, self.top + o.top, self.right + o.right, self.bottom + o.bottom)
    }
}

/// A radius for each corner of a rectangle. `4.0.into()` sets all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corners {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl Corners {
    /// Clockwise from the top left.
    pub const fn new(top_left: f32, top_right: f32, bottom_right: f32, bottom_left: f32) -> Self {
        Corners { top_left, top_right, bottom_right, bottom_left }
    }

    pub const fn all(v: f32) -> Self {
        Corners::new(v, v, v, v)
    }

    pub fn max(self) -> f32 {
        <[f32; 4]>::from(self).into_iter().fold(0.0, f32::max)
    }

    /// No corner rounder than `v`.
    pub fn at_most(self, v: f32) -> Self {
        self.map(|r| r.min(v))
    }

    /// The corners of a box that is smaller by `d` on every side.
    pub fn inside(self, d: f32) -> Self {
        self.map(|r| (r - d).max(0.0))
    }

    pub(crate) fn map(self, f: impl Fn(f32) -> f32) -> Self {
        Corners::new(f(self.top_left), f(self.top_right), f(self.bottom_right), f(self.bottom_left))
    }

    pub(crate) fn mix(self, o: Self, t: f32) -> Self {
        let (a, b) = (<[f32; 4]>::from(self), <[f32; 4]>::from(o));
        let [tl, tr, br, bl] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
        Corners::new(tl, tr, br, bl)
    }
}

impl From<f32> for Corners {
    fn from(v: f32) -> Self {
        Corners::all(v)
    }
}

impl From<Corners> for [f32; 4] {
    fn from(c: Corners) -> Self {
        [c.top_left, c.top_right, c.bottom_right, c.bottom_left]
    }
}

/// An sRGB colour with straight alpha.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Color = Color { r: 0, g: 0, b: 0, a: 0 };
    pub const WHITE: Color = Color::hex(0xffffff);
    pub const BLACK: Color = Color::hex(0x000000);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Color { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color { r, g, b, a }
    }

    /// `Color::hex(0xe93939)`
    pub const fn hex(v: u32) -> Self {
        Color::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }

    /// Multiplies the alpha by `f`, from 0.0 to 1.0.
    pub fn fade(self, f: f32) -> Self {
        Color { a: (self.a as f32 * f.clamp(0.0, 1.0)).round() as u8, ..self }
    }

    /// Blends from `self` (0.0) to `o` (1.0).
    pub fn mix(self, o: Color, t: f32) -> Self {
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)).round() as u8;
        Color { r: m(self.r, o.r), g: m(self.g, o.g), b: m(self.b, o.b), a: m(self.a, o.a) }
    }

    /// This colour on top of `o`, as one colour.
    pub(crate) fn over(self, o: Color) -> Self {
        let (top, under) = (self.a as f32 / 255.0, o.a as f32 / 255.0);
        let all = top + under * (1.0 - top);
        if all == 0.0 {
            return Color::TRANSPARENT;
        }
        Color { a: (all * 255.0).round() as u8, ..Color { a: 255, ..o }.mix(Color { a: 255, ..self }, top / all) }
    }

    /// Relative luminance as defined by WCAG.
    pub fn luminance(self) -> f32 {
        let c = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * c(self.r) + 0.7152 * c(self.g) + 0.0722 * c(self.b)
    }

    /// WCAG contrast ratio, from 1.0 to 21.0.
    pub fn contrast(self, o: Color) -> f32 {
        let (a, b) = (self.luminance(), o.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapping_keeps_neighbours_touching() {
        let a = Rect::new(0.0, 0.0, 10.4, 5.0).snapped(1.0);
        let b = Rect::new(10.4, 0.0, 10.4, 5.0).snapped(1.0);
        assert_eq!(a.right(), b.x);
        assert_eq!(b.right(), 21.0);
    }

    #[test]
    fn contrast_matches_known_values() {
        assert!((Color::WHITE.contrast(Color::BLACK) - 21.0).abs() < 0.01);
        assert!((Color::hex(0x777777).contrast(Color::WHITE) - 4.48).abs() < 0.01);
    }

    #[test]
    fn intersect_of_disjoint_rects_is_empty() {
        let r = Rect::new(0.0, 0.0, 5.0, 5.0).intersect(Rect::new(9.0, 9.0, 5.0, 5.0));
        assert_eq!((r.w, r.h), (0.0, 0.0));
    }
}
