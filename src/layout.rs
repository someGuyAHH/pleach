//! Layout vocabulary and the pure maths behind the containers.
//!
//! Layout runs in two directions. Minimum sizes are collected from the leaves up, then rectangles
//! are handed out from the window down. The rules follow Godot's, except that how a node sits in its
//! slot ([`Fill`]) and whether the slot grows (`expand`) are separate settings.

use crate::geom::{Rect, Vec2, vec2};

/// How a node sits inside the slot its container gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    /// Take the whole slot.
    #[default]
    Fill,
    Start,
    Center,
    End,
}

impl Align {
    /// Position and length along one axis.
    pub fn resolve(self, pos: f32, slot: f32, min: f32) -> (f32, f32) {
        match self {
            Align::Fill => (pos, slot),
            Align::Start => (pos, min),
            Align::Center => (pos + (slot - min) / 2.0, min),
            Align::End => (pos + slot - min, min),
        }
    }
}

/// Where a child of a plain [`Control`](crate::Control) sticks to its parent, as in Godot's anchor presets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Anchor {
    #[default]
    TopLeft,
    CenterTop,
    TopRight,
    TopWide,
    CenterLeft,
    Center,
    CenterRight,
    HCenterWide,
    BottomLeft,
    CenterBottom,
    BottomRight,
    BottomWide,
    LeftWide,
    VCenterWide,
    RightWide,
    FullRect,
}

impl Anchor {
    /// Left, top, right and bottom as fractions of the parent.
    pub fn edges(self) -> [f32; 4] {
        use Anchor::*;
        match self {
            TopLeft => [0.0, 0.0, 0.0, 0.0],
            CenterTop => [0.5, 0.0, 0.5, 0.0],
            TopRight => [1.0, 0.0, 1.0, 0.0],
            TopWide => [0.0, 0.0, 1.0, 0.0],
            CenterLeft => [0.0, 0.5, 0.0, 0.5],
            Center => [0.5, 0.5, 0.5, 0.5],
            CenterRight => [1.0, 0.5, 1.0, 0.5],
            HCenterWide => [0.0, 0.5, 1.0, 0.5],
            BottomLeft => [0.0, 1.0, 0.0, 1.0],
            CenterBottom => [0.5, 1.0, 0.5, 1.0],
            BottomRight => [1.0, 1.0, 1.0, 1.0],
            BottomWide => [0.0, 1.0, 1.0, 1.0],
            LeftWide => [0.0, 0.0, 0.0, 1.0],
            VCenterWide => [0.5, 0.0, 0.5, 1.0],
            RightWide => [1.0, 0.0, 1.0, 1.0],
            FullRect => [0.0, 0.0, 1.0, 1.0],
        }
    }

    /// Places a node of minimum size `min` in `parent`, `margin` away from the edges it touches.
    pub fn place(self, parent: Rect, min: Vec2, margin: f32) -> Rect {
        let [l, t, r, b] = self.edges();
        let axis = |from: f32, to: f32, len: f32, min: f32| {
            if from != to {
                (margin, (len - margin * 2.0).max(min))
            } else if from == 0.0 {
                (margin, min)
            } else if from == 1.0 {
                (len - min - margin, min)
            } else {
                ((len - min) / 2.0, min)
            }
        };
        let (x, w) = axis(l, r, parent.w, min.x);
        let (y, h) = axis(t, b, parent.h, min.y);
        Rect::new(parent.x + x, parent.y + y, w, h)
    }
}

/// One entry in a row or column that shares out space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    pub min: f32,
    pub expand: bool,
    pub ratio: f32,
}

impl Track {
    pub fn new(min: f32, expand: bool, ratio: f32) -> Self {
        Track { min, expand, ratio: if ratio > 0.0 { ratio } else { 1.0 } }
    }
}

/// Shares `total` between `tracks`. Expanding tracks split what the others leave, in proportion to
/// their ratio. A track whose share would be below its minimum keeps the minimum instead.
pub fn stretch(tracks: &[Track], total: f32) -> Vec<f32> {
    let mut grows: Vec<bool> = tracks.iter().map(|t| t.expand).collect();
    let mut free = total - tracks.iter().filter(|t| !t.expand).map(|t| t.min).sum::<f32>();
    loop {
        let ratios: f32 = tracks.iter().zip(&grows).filter(|(_, g)| **g).map(|(t, _)| t.ratio).sum();
        let share = |t: &Track| free * t.ratio / ratios;
        match tracks.iter().zip(&grows).position(|(t, g)| *g && share(t) < t.min) {
            Some(i) => {
                grows[i] = false;
                free -= tracks[i].min;
            }
            None => return tracks.iter().zip(&grows).map(|(t, g)| if *g { share(t) } else { t.min }).collect(),
        }
    }
}

/// Fits a node into a slot, honouring its alignment on both axes.
pub fn fit(slot: Rect, min: Vec2, h: Align, v: Align) -> Rect {
    let (x, w) = h.resolve(slot.x, slot.w, min.x);
    let (y, hh) = v.resolve(slot.y, slot.h, min.y);
    Rect::new(x, y, w, hh)
}

/// Total of `sizes` with `gap` between each.
pub(crate) fn with_gaps(sizes: impl ExactSizeIterator<Item = f32>, gap: f32) -> f32 {
    let n = sizes.len();
    sizes.sum::<f32>() + gap * n.saturating_sub(1) as f32
}

/// Column widths and row heights for a grid.
pub(crate) struct GridTracks {
    pub cols: Vec<Track>,
    pub rows: Vec<Track>,
}

impl GridTracks {
    /// `cells` is (minimum size, expands sideways, expands downwards) in reading order.
    pub fn new(columns: usize, cells: &[(Vec2, bool, bool)]) -> Self {
        let columns = columns.max(1);
        let empty = Track::new(0.0, false, 1.0);
        let mut cols = vec![empty; columns.min(cells.len())];
        let mut rows = vec![empty; cells.len().div_ceil(columns)];
        for (i, (min, hx, vx)) in cells.iter().enumerate() {
            let (c, r) = (&mut cols[i % columns], i / columns);
            c.min = c.min.max(min.x);
            c.expand |= hx;
            rows[r].min = rows[r].min.max(min.y);
            rows[r].expand |= vx;
        }
        GridTracks { cols, rows }
    }

    pub fn min_size(&self, gap: f32) -> Vec2 {
        vec2(with_gaps(self.cols.iter().map(|t| t.min), gap), with_gaps(self.rows.iter().map(|t| t.min), gap))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(min: f32, expand: bool, ratio: f32) -> Track {
        Track::new(min, expand, ratio)
    }

    #[test]
    fn fixed_tracks_keep_their_minimum() {
        assert_eq!(stretch(&[t(10.0, false, 1.0), t(20.0, false, 1.0)], 100.0), [10.0, 20.0]);
    }

    #[test]
    fn expanding_tracks_follow_their_ratio() {
        let s = stretch(&[t(5.0, true, 1.0), t(5.0, true, 2.0), t(5.0, true, 3.0)], 600.0);
        assert_eq!(s, [100.0, 200.0, 300.0]);
    }

    #[test]
    fn a_track_never_goes_below_its_minimum() {
        // An even split would be 50 each, but the first needs 80.
        assert_eq!(stretch(&[t(80.0, true, 1.0), t(10.0, true, 1.0)], 100.0), [80.0, 20.0]);
    }

    #[test]
    fn too_little_space_falls_back_to_minimums() {
        assert_eq!(stretch(&[t(80.0, true, 1.0), t(70.0, true, 1.0)], 100.0), [80.0, 70.0]);
        assert!(stretch(&[], 50.0).is_empty());
    }

    #[test]
    fn anchors_respect_margin_and_parent_offset() {
        let p = Rect::new(100.0, 50.0, 400.0, 300.0);
        let m = vec2(40.0, 20.0);
        assert_eq!(Anchor::BottomRight.place(p, m, 16.0), Rect::new(444.0, 314.0, 40.0, 20.0));
        assert_eq!(Anchor::BottomWide.place(p, m, 16.0), Rect::new(116.0, 314.0, 368.0, 20.0));
        assert_eq!(Anchor::Center.place(p, m, 16.0), Rect::new(280.0, 190.0, 40.0, 20.0));
        assert_eq!(Anchor::FullRect.place(p, m, 0.0), p);
    }

    #[test]
    fn grid_tracks_take_the_largest_cell() {
        let cells = [(vec2(10.0, 5.0), false, false), (vec2(30.0, 8.0), true, false), (vec2(20.0, 4.0), false, true)];
        let g = GridTracks::new(2, &cells);
        assert_eq!((g.cols[0].min, g.cols[1].min, g.rows[0].min, g.rows[1].min), (20.0, 30.0, 8.0, 4.0));
        assert!(!g.cols[0].expand && g.cols[1].expand && g.rows[1].expand);
        assert_eq!(g.min_size(6.0), vec2(56.0, 18.0));
    }
}
