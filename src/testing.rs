//! Driving an interface from code, without a window.
//!
//! ```
//! use pleach::{prelude::*, testing::Harness};
//!
//! let mut t = Harness::new(300.0, 100.0);
//! let root = t.ui.root();
//! let button = t.ui.add(root, Button::new("Press me"));
//! let label = t.ui.add(root, Label::new(""));
//! t.ui.connect(button, Button::PRESSED, move |ui, _| ui[label].set_text("Pressed"));
//!
//! t.click(button);
//! assert_eq!(t.ui[label].get_text(), "Pressed");
//! ```

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use unicode_segmentation::UnicodeSegmentation;

use crate::{
    geom::{Rect, Vec2, vec2},
    ui::{FileDrop, Input, Ui},
    widget::{Key, KeyPress, Mods, MouseButton, NodeId},
};

/// A [`Ui`] with its own clock and helpers that act like a user.
///
/// Motion is off, so changes show at once. Turn it on with [`Ui::set_motion`] to test animations.
pub struct Harness {
    pub ui: Ui,
    now: Instant,
}

impl Harness {
    pub fn new(width: f32, height: f32) -> Self {
        let mut ui = Ui::new();
        ui.set_motion(false);
        ui.resize(vec2(width, height), 1.0);
        let now = Instant::now();
        ui.tick(now);
        Harness { ui, now }
    }

    /// Where a node is after the next layout.
    pub fn rect(&mut self, node: impl Into<NodeId>) -> Rect {
        self.ui.layout();
        self.ui.rect(node)
    }

    /// Lets time pass, in small steps so that repeating timers run as they would for real. While
    /// something moves, each step of 10 milliseconds is a frame.
    pub fn advance(&mut self, time: Duration) {
        let end = self.now + time;
        while self.now < end {
            self.now = (self.now + Duration::from_millis(10)).min(end);
            self.ui.tick(self.now);
            if self.ui.is_moving() {
                self.ui.paint();
            }
        }
    }

    pub fn move_to(&mut self, pos: Vec2) {
        self.ui.input(Input::PointerMoved(pos));
    }

    pub fn hover(&mut self, node: impl Into<NodeId>) {
        let c = self.rect(node).center();
        self.move_to(c);
    }

    pub fn press(&mut self) {
        self.ui.input(Input::Pressed(MouseButton::Left));
    }

    pub fn release(&mut self) {
        self.ui.input(Input::Released(MouseButton::Left));
    }

    /// A single click. Long enough after the last one not to count as a double click.
    pub fn click_at(&mut self, pos: Vec2) {
        self.advance(Duration::from_millis(500));
        self.move_to(pos);
        self.press();
        self.release();
    }

    /// Clicks the middle of a node.
    pub fn click(&mut self, node: impl Into<NodeId>) {
        let c = self.rect(node).center();
        self.click_at(c);
    }

    pub fn double_click_at(&mut self, pos: Vec2) {
        self.click_at(pos);
        self.press();
        self.release();
    }

    /// Presses at `from`, moves to `to` and lets go.
    pub fn drag(&mut self, from: Vec2, to: Vec2) {
        self.advance(Duration::from_millis(500));
        self.move_to(from);
        self.press();
        self.move_to((from + to) * 0.5);
        self.move_to(to);
        self.release();
    }

    /// Scrolls down by `pixels` with the pointer over a node.
    pub fn scroll(&mut self, node: impl Into<NodeId>, pixels: f32) {
        self.hover(node);
        self.ui.input(Input::Scrolled(vec2(0.0, pixels)));
    }

    /// Switches to another window.
    pub fn lose_focus(&mut self) {
        self.ui.input(Input::FocusLost);
    }

    /// Switches to this window, for the first time or again.
    pub fn gain_focus(&mut self) {
        self.ui.input(Input::FocusGained);
    }

    /// Holds files from another program over the window.
    pub fn hover_files(&mut self, files: impl IntoIterator<Item = impl Into<PathBuf>>) {
        let files = files.into_iter().map(Into::into).collect();
        self.ui.input(Input::FileDrop(FileDrop::Hovered(files)));
    }

    /// Holds files from another program over this place, as X11 tells it.
    pub fn hover_files_at(&mut self, pos: Vec2, files: impl IntoIterator<Item = impl Into<PathBuf>>) {
        self.ui.input(Input::FilesAt(pos));
        self.hover_files(files);
    }

    /// Lets go of files from another program at this place.
    pub fn drop_files_at(&mut self, pos: Vec2, files: impl IntoIterator<Item = impl Into<PathBuf>>) {
        self.ui.input(Input::FilesAt(pos));
        self.drop_files(files);
    }

    /// Drags them away again.
    pub fn leave_files(&mut self) {
        self.ui.input(Input::FileDrop(FileDrop::Left));
    }

    /// Lets go of files over the window. A real window always hears of them with
    /// [`hover_files`](Harness::hover_files) first.
    pub fn drop_files(&mut self, files: impl IntoIterator<Item = impl Into<PathBuf>>) {
        let files = files.into_iter().map(Into::into).collect();
        self.ui.input(Input::FileDrop(FileDrop::Dropped(files)));
    }

    pub fn key(&mut self, key: Key) {
        self.key_with(key, Mods::NONE);
    }

    pub fn key_with(&mut self, key: Key, mods: Mods) {
        let text = (key == Key::Space).then(|| " ".to_owned());
        self.ui.input(Input::Key(KeyPress { key, mods, text, repeat: false }));
    }

    /// Types into whatever has focus, one character at a time.
    pub fn type_text(&mut self, text: &str) {
        for g in text.graphemes(true) {
            let key = match g {
                " " => Key::Space,
                "\n" => Key::Enter,
                _ => g.chars().next().map_or(Key::Other, |c| Key::Char(c.to_ascii_lowercase())),
            };
            self.ui.input(Input::Key(KeyPress { key, mods: Mods::NONE, text: Some(g.into()), repeat: false }));
        }
    }
}
