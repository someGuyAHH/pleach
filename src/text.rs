//! Text shaping and measuring, on top of `cosmic-text`.

use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
    sync::Arc,
};

use cosmic_text::{Attrs, Buffer, Cursor, Family, FontSystem, Metrics, Shaping, Weight, Wrap, fontdb};

use crate::{
    geom::{Rect, Vec2, vec2},
    layout::Align,
};

/// The font that ships with the library.
pub const DEFAULT_FONT: &str = "Atkinson Hyperlegible Next";

const BUNDLED: [&[u8]; 2] = [
    include_bytes!("../assets/fonts/AtkinsonHyperlegibleNext-Regular.ttf"),
    include_bytes!("../assets/fonts/AtkinsonHyperlegibleNext-SemiBold.ttf"),
];

/// Family, size and weight.
#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    pub family: Rc<str>,
    pub size: f32,
    pub bold: bool,
}

impl Font {
    /// Height of one line of text.
    pub fn line_height(&self) -> f32 {
        (self.size * 1.4).ceil()
    }
}

/// A shaped piece of text, ready to measure or draw. Positions are relative to its top-left corner.
pub struct TextLayout {
    pub(crate) buffer: Buffer,
    /// Byte offset where each `\n`-separated line starts.
    starts: Vec<usize>,
    size: Vec2,
    line_height: f32,
}

impl TextLayout {
    pub fn size(&self) -> Vec2 {
        self.size
    }

    pub fn line_height(&self) -> f32 {
        self.line_height
    }

    fn split(&self, byte: usize) -> Cursor {
        let line = self.starts.partition_point(|s| *s <= byte).saturating_sub(1);
        Cursor::new(line, byte - self.starts[line])
    }

    /// Top of the caret that sits before `byte`.
    pub fn caret(&self, byte: usize) -> Vec2 {
        let cursor = self.split(byte);
        let mut found = Vec2::ZERO;
        for run in self.buffer.layout_runs().filter(|r| r.line_i == cursor.line) {
            if run.glyphs.is_empty() {
                return vec2(0.0, run.line_top);
            }
            // At a soft wrap both lines match; the later one wins, so the caret follows typing.
            if run.glyphs.iter().map(|g| g.start).min() <= Some(cursor.index)
                && let Some(x) = run.cursor_position(&cursor)
            {
                found = vec2(x, run.line_top);
            }
        }
        found
    }

    /// The byte offset closest to a point.
    pub fn hit(&self, p: Vec2) -> usize {
        let p = vec2(p.x.max(0.0), p.y.clamp(0.0, (self.size.y - 1.0).max(0.0)));
        self.buffer.hit(p.x, p.y).map_or(0, |c| self.starts.get(c.line).copied().unwrap_or(0) + c.index)
    }

    /// Rectangles covering the text between two byte offsets.
    pub fn selection(&self, from: usize, to: usize) -> Vec<Rect> {
        let mut out = Vec::new();
        for run in self.buffer.layout_runs() {
            let base = self.starts.get(run.line_i).copied().unwrap_or(0);
            let (Some(first), Some(last)) =
                (run.glyphs.iter().map(|g| g.start).min(), run.glyphs.iter().map(|g| g.end).max())
            else {
                continue;
            };
            let (s, e) = (from.max(base + first), to.min(base + last));
            if s >= e {
                continue;
            }
            let x = |b: usize| run.cursor_position(&Cursor::new(run.line_i, b - base)).unwrap_or(0.0);
            let (a, b) = (x(s), x(e));
            out.push(Rect::new(a.min(b), run.line_top, (a - b).abs(), run.line_height));
        }
        out
    }
}

struct Cached {
    text: Box<str>,
    layout: Rc<TextLayout>,
    used: u64,
}

/// Shapes text and remembers the results.
pub struct TextSystem {
    pub(crate) fonts: FontSystem,
    cache: HashMap<u64, Cached>,
    frame: u64,
    system_loaded: bool,
    /// Bumped when fonts are added, so glyph caches know to start over.
    pub(crate) generation: u64,
}

impl Default for TextSystem {
    fn default() -> Self {
        let mut db = fontdb::Database::new();
        for data in BUNDLED {
            db.load_font_source(fontdb::Source::Binary(Arc::new(data)));
        }
        db.set_sans_serif_family(DEFAULT_FONT);
        let locale = std::env::var("LANG").ok().and_then(|l| Some(l.split('.').next()?.replace('_', "-")));
        let locale = locale.filter(|l| l.len() >= 2 && l != "POSIX").unwrap_or_else(|| "en-US".into());
        TextSystem {
            fonts: FontSystem::new_with_locale_and_db(locale, db),
            cache: HashMap::new(),
            frame: 0,
            system_loaded: false,
            generation: 0,
        }
    }
}

impl TextSystem {
    /// Adds a font from TTF or OTF data. Use it by naming its family in the theme.
    pub fn add_font(&mut self, data: Vec<u8>) {
        self.fonts.db_mut().load_font_data(data);
        self.cache.clear();
        self.generation += 1;
    }

    /// Scanning every installed font is slow, so it waits until something needs one.
    fn load_system_fonts(&mut self) {
        self.system_loaded = true;
        self.fonts.db_mut().load_system_fonts();
        self.cache.clear();
        self.generation += 1;
    }

    fn has_family(&self, family: &str) -> bool {
        self.fonts.db().faces().any(|f| f.families.iter().any(|(n, _)| n == family))
    }

    /// Shapes `text`, wrapping at `wrap` pixels if given.
    pub fn layout(&mut self, text: &str, font: &Font, wrap: Option<f32>) -> Rc<TextLayout> {
        self.layout_in(text, font, wrap, wrap.is_some(), Align::Start)
    }

    /// Like `layout`, with every line aligned inside `width`.
    pub(crate) fn layout_in(
        &mut self,
        text: &str,
        font: &Font,
        width: Option<f32>,
        wraps: bool,
        align: Align,
    ) -> Rc<TextLayout> {
        let mut h = DefaultHasher::new();
        (text, &*font.family, font.size.to_bits(), font.bold, width.map(f32::to_bits), wraps, align).hash(&mut h);
        let key = h.finish();
        if let Some(c) = self.cache.get_mut(&key)
            && *c.text == *text
        {
            c.used = self.frame;
            return c.layout.clone();
        }
        if !self.system_loaded && !self.has_family(&font.family) {
            self.load_system_fonts();
        }
        let mut layout = self.shape(text, font, width, wraps, align);
        let missing = |l: &TextLayout| l.buffer.layout_runs().any(|r| r.glyphs.iter().any(|g| g.glyph_id == 0));
        if !self.system_loaded && missing(&layout) {
            self.load_system_fonts();
            layout = self.shape(text, font, width, wraps, align);
        }
        let layout = Rc::new(layout);
        self.cache.insert(key, Cached { text: text.into(), layout: layout.clone(), used: self.frame });
        layout
    }

    fn shape(&mut self, text: &str, font: &Font, width: Option<f32>, wraps: bool, align: Align) -> TextLayout {
        let line_height = font.line_height();
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(font.size, line_height));
        buffer.set_wrap(if wraps { Wrap::WordOrGlyph } else { Wrap::None });
        buffer.set_size(width, None);
        let weight = if font.bold { Weight::SEMIBOLD } else { Weight::NORMAL };
        let attrs = Attrs::new().family(Family::Name(&font.family)).weight(weight);
        let align = match align {
            Align::Fill | Align::Start => None,
            Align::Center => Some(cosmic_text::Align::Center),
            Align::End => Some(cosmic_text::Align::Right),
        };
        buffer.set_text(text, &attrs, Shaping::Advanced, align);
        buffer.shape_until_scroll(&mut self.fonts, false);
        let (mut w, mut h) = (0.0f32, 0.0f32);
        for run in buffer.layout_runs() {
            w = w.max(run.line_w);
            h = h.max(run.line_top + run.line_height);
        }
        let starts = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
        TextLayout { buffer, starts, size: vec2(w.ceil(), h.max(line_height)), line_height }
    }

    /// Forgets text that has not been drawn or measured for a while.
    pub(crate) fn end_frame(&mut self) {
        self.frame += 1;
        if self.frame.is_multiple_of(64) {
            let oldest = self.frame.saturating_sub(128);
            self.cache.retain(|_, c| c.used >= oldest);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_aligned_on_its_own() {
        let mut t = TextSystem::default();
        let font = Font { family: DEFAULT_FONT.into(), size: 16.0, bold: false };
        let text = "short\na rather longer line";
        let starts = |l: &TextLayout| [l.caret(0).x, l.caret(6).x];
        let widths = ["short", "a rather longer line"].map(|s| t.layout(s, &font, None).size().x);
        for wraps in [true, false] {
            let l = t.layout_in(text, &font, Some(300.0), wraps, Align::End);
            for (x, w) in starts(&l).into_iter().zip(widths) {
                assert!((x - (300.0 - w)).abs() < 1.5, "{x} for a width of {w}");
            }
            let l = t.layout_in(text, &font, Some(300.0), wraps, Align::Center);
            assert!((starts(&l)[0] - (300.0 - widths[0]) / 2.0).abs() < 1.5);
            assert_eq!(starts(&t.layout_in(text, &font, Some(300.0), wraps, Align::Start)), [0.0, 0.0]);
        }
    }

    fn font() -> Font {
        Font { family: DEFAULT_FONT.into(), size: 16.0, bold: false }
    }

    #[test]
    fn measures_and_caches() {
        let mut t = TextSystem::default();
        let short = t.layout("Hi", &font(), None);
        let long = t.layout("Hi there", &font(), None);
        assert!(long.size().x > short.size().x && short.size().x > 5.0);
        assert_eq!(short.size().y, 23.0);
        assert!(Rc::ptr_eq(&short, &t.layout("Hi", &font(), None)));
        assert!(t.layout("Hi", &Font { bold: true, ..font() }, None).size().x > 0.0);
        assert!(!t.system_loaded, "plain Latin text must not need system fonts");
    }

    #[test]
    fn wrapping_adds_lines() {
        let mut t = TextSystem::default();
        let text = "several words that need more than one line";
        let one = t.layout(text, &font(), None).size();
        let many = t.layout(text, &font(), Some(100.0)).size();
        assert!(many.y >= one.y * 3.0 && many.x <= 100.0);
    }

    #[test]
    fn caret_and_hit_agree() {
        let mut t = TextSystem::default();
        let l = t.layout("one\ntwo\n\nfour", &font(), None);
        for byte in [0, 2, 3, 4, 7, 8, 9, 11, 13] {
            let c = l.caret(byte);
            assert_eq!(l.hit(c + vec2(0.1, 4.0)), byte, "byte {byte} at {c:?}");
        }
        assert_eq!(l.caret(9).y, 23.0 * 3.0);
    }

    #[test]
    fn selection_covers_each_line() {
        let mut t = TextSystem::default();
        let l = t.layout("one\ntwo", &font(), None);
        let r = l.selection(1, 6);
        assert_eq!(r.len(), 2);
        assert!(r[0].x > 0.0 && r[1].x == 0.0 && r[1].y == 23.0);
    }

    #[test]
    fn turkish_text_uses_the_bundled_font() {
        let mut t = TextSystem::default();
        t.layout("Işık, ğüşiöç İĞÜŞÖÇ", &font(), None);
        assert!(!t.system_loaded);
    }
}
