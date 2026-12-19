//! Text editing without any drawing: caret, selection, clipboard and undo.

use unicode_segmentation::UnicodeSegmentation;

use crate::{
    ui::Clipboard,
    widget::{Key, KeyPress},
};

const UNDO_LIMIT: usize = 500;

/// One reversible replacement.
#[derive(Clone, Debug)]
struct Change {
    at: usize,
    removed: String,
    inserted: String,
    /// Caret and anchor from before the change.
    before: (usize, usize),
}

/// A string with a caret. Offsets are bytes and always sit between whole characters.
#[derive(Clone, Debug, Default)]
pub(crate) struct Editor {
    text: String,
    caret: usize,
    /// The other end of the selection. Equal to `caret` when nothing is selected.
    anchor: usize,
    undo: Vec<Change>,
    redo: Vec<Change>,
    /// Whether the next typed character joins the previous undo step.
    joining: bool,
}

/// What a key press did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Ignored,
    /// Only the caret or selection moved, or nothing needed to change.
    Moved,
    Changed,
}

impl Editor {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    /// Start and end of the selection, in order.
    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn has_selection(&self) -> bool {
        self.caret != self.anchor
    }

    pub fn selected(&self) -> &str {
        let (s, e) = self.selection();
        &self.text[s..e]
    }

    /// Replaces everything and forgets the undo history.
    pub fn reset(&mut self, text: String) {
        let caret = text.len();
        *self = Editor { text, caret, anchor: caret, ..Editor::default() };
    }

    pub fn move_to(&mut self, byte: usize, select: bool) {
        self.caret = byte.min(self.text.len());
        while !self.text.is_char_boundary(self.caret) {
            self.caret -= 1;
        }
        if !select {
            self.anchor = self.caret;
        }
        self.joining = false;
    }

    pub fn select(&mut self, from: usize, to: usize) {
        self.move_to(from, false);
        self.move_to(to, true);
    }

    pub fn select_all(&mut self) {
        self.select(0, self.text.len());
    }

    /// Selects the word or gap around a position.
    pub fn select_word(&mut self, byte: usize) {
        let line = self.line_start(byte)..self.line_end(byte);
        let word = self.text[line.clone()]
            .split_word_bound_indices()
            .map(|(i, w)| (line.start + i, line.start + i + w.len()))
            .find(|(_, e)| byte < *e)
            .or_else(|| {
                self.text[line.clone()].split_word_bound_indices().next_back().map(|(i, _)| (line.start + i, line.end))
            });
        if let Some((s, e)) = word {
            self.select(s, e);
        }
    }

    pub fn select_line(&mut self, byte: usize) {
        self.select(self.line_start(byte), self.line_end(byte));
    }

    pub fn line_start(&self, byte: usize) -> usize {
        self.text[..byte].rfind('\n').map_or(0, |i| i + 1)
    }

    pub fn line_end(&self, byte: usize) -> usize {
        self.text[byte..].find('\n').map_or(self.text.len(), |i| byte + i)
    }

    fn next(&self, from: usize) -> usize {
        self.text[from..].graphemes(true).next().map_or(from, |g| from + g.len())
    }

    fn prev(&self, from: usize) -> usize {
        self.text[..from].graphemes(true).next_back().map_or(0, |g| from - g.len())
    }

    /// Moves the caret back by one character.
    pub fn step_back(&mut self, select: bool) {
        self.move_to(self.prev(self.caret), select);
    }

    fn next_word(&self, from: usize) -> usize {
        self.text[from..].unicode_word_indices().next().map_or(self.text.len(), |(i, w)| from + i + w.len())
    }

    fn prev_word(&self, from: usize) -> usize {
        self.text[..from].unicode_word_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn replace(&mut self, start: usize, end: usize, with: &str) -> bool {
        if start == end && with.is_empty() {
            return false;
        }
        let typed = start == end && with.graphemes(true).count() == 1 && with != "\n";
        let before = (self.caret, self.anchor);
        let removed: String = self.text[start..end].into();
        self.text.replace_range(start..end, with);
        self.redo.clear();
        match self.undo.last_mut() {
            Some(c) if typed && self.joining && c.at + c.inserted.len() == start => c.inserted.push_str(with),
            _ => {
                self.undo.push(Change { at: start, removed, inserted: with.into(), before });
                if self.undo.len() > UNDO_LIMIT {
                    self.undo.remove(0);
                }
            }
        }
        self.move_to(start + with.len(), false);
        // A space ends the step, so undo goes back roughly one word at a time.
        self.joining = typed && !with.trim().is_empty();
        true
    }

    /// Types or pastes over the selection.
    pub fn insert(&mut self, text: &str) -> bool {
        let (s, e) = self.selection();
        self.replace(s, e, text)
    }

    fn delete_to(&mut self, to: usize) -> bool {
        let (s, e) = if self.has_selection() { self.selection() } else { (self.caret.min(to), self.caret.max(to)) };
        self.replace(s, e, "")
    }

    pub fn undo(&mut self) -> bool {
        let Some(c) = self.undo.pop() else { return false };
        self.text.replace_range(c.at..c.at + c.inserted.len(), &c.removed);
        (self.caret, self.anchor) = c.before;
        self.joining = false;
        self.redo.push(c);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(c) = self.redo.pop() else { return false };
        self.text.replace_range(c.at..c.at + c.removed.len(), &c.inserted);
        self.move_to(c.at + c.inserted.len(), false);
        self.undo.push(c);
        true
    }

    /// Handles the keys that work the same in every text field. Enter, Up, Down, Home and End are
    /// left to the caller when `multiline` is set, since they depend on how the text is laid out.
    pub fn key(&mut self, k: &KeyPress, clipboard: &mut dyn Clipboard, multiline: bool, read_only: bool) -> Outcome {
        use Outcome::*;
        let (shift, ctrl) = (k.mods.shift, k.mods.ctrl);
        let edited = |done: bool| if done { Changed } else { Moved };
        let clean = |t: String| {
            let t = t.replace("\r\n", "\n").replace('\r', "\n");
            if multiline { t } else { t.replace('\n', " ") }
        };
        match k.key {
            Key::Left | Key::Right => {
                let right = k.key == Key::Right;
                let to = match (right, ctrl) {
                    // Without shift, an arrow first collapses the selection to its edge.
                    _ if self.has_selection() && !shift && !ctrl => {
                        if right {
                            self.selection().1
                        } else {
                            self.selection().0
                        }
                    }
                    (false, false) => self.prev(self.caret),
                    (true, false) => self.next(self.caret),
                    (false, true) => self.prev_word(self.caret),
                    (true, true) => self.next_word(self.caret),
                };
                self.move_to(to, shift);
                Moved
            }
            Key::Home if !multiline || ctrl => {
                self.move_to(0, shift);
                Moved
            }
            Key::End if !multiline || ctrl => {
                self.move_to(self.text.len(), shift);
                Moved
            }
            Key::Char('a') if ctrl => {
                self.select_all();
                Moved
            }
            Key::Char('c') if ctrl => {
                if self.has_selection() {
                    clipboard.set(self.selected());
                }
                Moved
            }
            _ if read_only => Ignored,
            Key::Char('x') if ctrl => {
                if self.has_selection() {
                    clipboard.set(self.selected());
                }
                edited(self.has_selection() && self.insert(""))
            }
            Key::Char('v') if ctrl => edited(clipboard.get().is_some_and(|t| !t.is_empty() && self.insert(&clean(t)))),
            Key::Char('z') if ctrl && !shift => edited(self.undo()),
            Key::Char('z') | Key::Char('y') if ctrl => edited(self.redo()),
            Key::Backspace => {
                let to = if ctrl { self.prev_word(self.caret) } else { self.prev(self.caret) };
                edited(self.delete_to(to))
            }
            Key::Delete => {
                let to = if ctrl { self.next_word(self.caret) } else { self.next(self.caret) };
                edited(self.delete_to(to))
            }
            Key::Enter if multiline => edited(self.insert("\n")),
            Key::Enter | Key::Tab | Key::Escape => Ignored,
            _ if ctrl || k.mods.alt => Ignored,
            _ => match k.text.as_deref().filter(|t| !t.is_empty() && !t.chars().any(char::is_control)) {
                Some(t) => edited(self.insert(t)),
                None => Ignored,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::Mods;

    #[derive(Default)]
    struct Clip(String);

    impl Clipboard for Clip {
        fn get(&mut self) -> Option<String> {
            Some(self.0.clone())
        }
        fn set(&mut self, t: &str) {
            self.0 = t.into();
        }
    }

    fn with(text: &str) -> Editor {
        let mut e = Editor::default();
        e.reset(text.into());
        e
    }

    fn press(e: &mut Editor, c: &mut Clip, key: Key, mods: Mods) -> Outcome {
        e.key(&KeyPress { key, mods, text: None, repeat: false }, c, true, false)
    }

    fn type_in(e: &mut Editor, text: &str) {
        for ch in text.graphemes(true) {
            e.insert(ch);
        }
    }

    #[test]
    fn typing_is_undone_a_word_at_a_time() {
        let mut e = with("");
        type_in(&mut e, "two words");
        assert!(e.undo());
        assert_eq!(e.text(), "two ");
        assert!(e.undo());
        assert_eq!(e.text(), "");
        assert!(!e.undo());
        assert!(e.redo() && e.redo() && !e.redo());
        assert_eq!((e.text(), e.caret()), ("two words", 9));
    }

    #[test]
    fn moving_the_caret_starts_a_new_undo_step() {
        let mut e = with("");
        type_in(&mut e, "ab");
        e.move_to(0, false);
        type_in(&mut e, "cd");
        assert_eq!(e.text(), "cdab");
        e.undo();
        assert_eq!((e.text(), e.caret()), ("ab", 0));
    }

    #[test]
    fn replacing_a_selection_restores_it_on_undo() {
        let mut e = with("hello world");
        e.select(0, 5);
        e.insert("bye");
        assert_eq!(e.text(), "bye world");
        e.undo();
        assert_eq!((e.text(), e.selection()), ("hello world", (0, 5)));
    }

    #[test]
    fn deletes_whole_characters() {
        // A family emoji is many code points but one character to a reader.
        let mut e = with("aé👨‍👩‍👧");
        let mut c = Clip::default();
        press(&mut e, &mut c, Key::Backspace, Mods::NONE);
        assert_eq!(e.text(), "aé");
        press(&mut e, &mut c, Key::Backspace, Mods::NONE);
        assert_eq!(e.text(), "a");
    }

    #[test]
    fn word_movement_and_deletion() {
        let (mut e, mut c) = (with("one two, three"), Clip::default());
        press(&mut e, &mut c, Key::Left, Mods::CTRL);
        assert_eq!(e.caret(), 9);
        press(&mut e, &mut c, Key::Left, Mods::CTRL);
        assert_eq!(e.caret(), 4);
        press(&mut e, &mut c, Key::Right, Mods::CTRL);
        assert_eq!(e.caret(), 7);
        press(&mut e, &mut c, Key::Backspace, Mods::CTRL);
        assert_eq!(e.text(), "one , three");
    }

    #[test]
    fn clipboard_round_trip() {
        let (mut e, mut c) = (with("cut me"), Clip::default());
        e.select(0, 4);
        assert_eq!(press(&mut e, &mut c, Key::Char('x'), Mods::CTRL), Outcome::Changed);
        assert_eq!((e.text(), c.0.as_str()), ("me", "cut "));
        press(&mut e, &mut c, Key::End, Mods::CTRL);
        press(&mut e, &mut c, Key::Char('v'), Mods::CTRL);
        assert_eq!(e.text(), "mecut ");
    }

    #[test]
    fn single_line_fields_flatten_pasted_lines() {
        let (mut e, mut c) = (with(""), Clip("a\r\nb".into()));
        e.key(&KeyPress { key: Key::Char('v'), mods: Mods::CTRL, text: None, repeat: false }, &mut c, false, false);
        assert_eq!(e.text(), "a b");
    }

    #[test]
    fn read_only_fields_can_still_be_copied() {
        let (mut e, mut c) = (with("fixed"), Clip::default());
        let mut key = |key, text: Option<&str>, mods| {
            e.key(&KeyPress { key, mods, text: text.map(Into::into), repeat: false }, &mut c, false, true)
        };
        assert_eq!(key(Key::Char('a'), None, Mods::CTRL), Outcome::Moved);
        assert_eq!(key(Key::Char('c'), None, Mods::CTRL), Outcome::Moved);
        assert_eq!(key(Key::Char('q'), Some("q"), Mods::NONE), Outcome::Ignored);
        assert_eq!((e.text(), c.0.as_str()), ("fixed", "fixed"));
    }

    #[test]
    fn arrows_collapse_a_selection() {
        let (mut e, mut c) = (with("abcdef"), Clip::default());
        e.select(2, 4);
        press(&mut e, &mut c, Key::Left, Mods::NONE);
        assert_eq!((e.caret(), e.has_selection()), (2, false));
    }

    #[test]
    fn double_click_selects_a_word() {
        let mut e = with("pick this word");
        e.select_word(6);
        assert_eq!(e.selected(), "this");
        e.select_word(14);
        assert_eq!(e.selected(), "word");
    }
}
