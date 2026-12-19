//! Packs small images into one texture, row by row.

/// Hands out space for rectangles in a square.
pub(crate) struct Shelves {
    size: u32,
    /// Top, height and used width of each row.
    rows: Vec<(u32, u32, u32)>,
}

impl Shelves {
    pub fn new(size: u32) -> Self {
        Shelves { size, rows: Vec::new() }
    }

    /// Finds room for a `w` by `h` image. Returns its top-left corner, or `None` if it is full.
    pub fn add(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        // One spare pixel keeps neighbours from bleeding into each other.
        let (w, h) = (w + 1, h + 1);
        if w > self.size {
            return None;
        }
        // A row much taller than the image would waste space, so those are skipped.
        let fits = |r: &&mut (u32, u32, u32)| r.1 >= h && r.1 <= h + h / 2 + 4 && r.2 + w <= self.size;
        if let Some(r) = self.rows.iter_mut().filter(fits).min_by_key(|r| r.1) {
            r.2 += w;
            return Some((r.2 - w, r.0));
        }
        let top = self.rows.last().map_or(0, |r| r.0 + r.1);
        if top + h > self.size {
            return None;
        }
        self.rows.push((top, h, w));
        Some((0, top))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_never_overlap_and_it_fills_up() {
        let mut s = Shelves::new(64);
        let mut placed: Vec<(u32, u32, u32, u32)> = Vec::new();
        let mut i = 0u32;
        while let Some((x, y)) = s.add(5 + i % 7, 6 + i % 5) {
            let (w, h) = (5 + i % 7, 6 + i % 5);
            assert!(x + w <= 64 && y + h <= 64);
            assert!(placed.iter().all(|(a, b, c, d)| x >= a + c || x + w <= *a || y >= b + d || y + h <= *b));
            placed.push((x, y, w, h));
            i += 1;
        }
        assert!(placed.len() > 20);
        assert!(s.add(100, 1).is_none());
    }
}
