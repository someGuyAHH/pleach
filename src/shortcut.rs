//! Keys that work anywhere in the window.

use std::ops::Add;

use slotmap::new_key_type;

use crate::widget::{Key, KeyPress, Mods};

new_key_type! {
    /// Identifies a shortcut, to remove it with [`Ui::remove_shortcut`](crate::Ui::remove_shortcut).
    pub struct ShortcutId;
}

/// A key with its modifiers, for [`Ui::shortcut`](crate::Ui::shortcut).
///
/// A plain [`Key`] turns into one, and so does a sum:
///
/// ```
/// use pleach::prelude::*;
///
/// let find = Mods::CTRL + Key::Char('f');
/// let redo = Mods::CTRL + Mods::SHIFT + Key::Char('z');
/// let seek = Shortcut::new(Key::Right).repeats(true);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub key: Key,
    pub mods: Mods,
    /// Whether holding the key runs it again and again.
    pub repeats: bool,
}

impl Shortcut {
    pub fn new(keys: impl Into<Shortcut>) -> Self {
        keys.into()
    }

    pub fn repeats(mut self, v: bool) -> Self {
        self.repeats = v;
        self
    }

    pub(crate) fn matches(&self, k: &KeyPress) -> bool {
        // Whether a symbol needs Shift depends on the keyboard.
        let symbol = matches!(self.key, Key::Char(c) if !c.is_alphabetic());
        let shift = self.mods.shift || (symbol && k.mods.shift);
        self.key == k.key && Mods { shift, ..self.mods } == k.mods
    }
}

impl From<Key> for Shortcut {
    fn from(key: Key) -> Self {
        Shortcut { key, mods: Mods::NONE, repeats: false }
    }
}

impl Add<Key> for Mods {
    type Output = Shortcut;
    fn add(self, key: Key) -> Shortcut {
        Shortcut { key, mods: self, repeats: false }
    }
}

impl Add for Mods {
    type Output = Mods;
    fn add(self, o: Mods) -> Mods {
        Mods { shift: self.shift || o.shift, ctrl: self.ctrl || o.ctrl, alt: self.alt || o.alt }
    }
}
