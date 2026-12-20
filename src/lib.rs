//! A desktop GUI library with a Godot-style node tree.
//!
//! An interface is a tree of nodes. Each node has one [`Widget`], which decides what it looks like
//! and does, and a set of [`Props`] that every node shares, such as its name and how it sits in its
//! container. [`Ui`] owns the tree. You keep [`Handle`]s, which are small, copyable and typed.
//!
//! ```no_run
//! use pleach::prelude::*;
//!
//! fn main() -> pleach::Result {
//!     App::new("Hello").size(400, 200).run(|ui| {
//!         let root = ui.root();
//!         let column = ui.add(root, VBoxContainer::new());
//!         let label = ui.add(column, Label::new("Not pressed yet"));
//!         let button = ui.add(column, Button::new("Press me"));
//!         ui.connect(button, Button::PRESSED, move |ui, _| ui[label].set_text("Pressed"));
//!     })
//! }
//! ```
//!
//! Where to look next:
//! - [`scene!`] describes a whole tree at once.
//! - [`Props`] lists the settings every node has, and [`Anchor`] and [`Align`] how nodes are placed.
//! - [`Theme`] changes the look, and [`Widget`] shows how to write your own widget.
//! - [`testing::Harness`] runs an interface without a window.

mod app;
mod cx;
mod draw;
mod edit;
mod fonts;
mod geom;
mod images;
mod layout;
mod motion;
mod remote;
pub mod render;
mod scene;
mod shader;
mod shortcut;
mod signal;
pub mod testing;
mod text;
mod theme;
mod theme_file;
mod ui;
mod watch;
mod widget;
mod widgets;

pub use app::App;
pub use cx::Cx;
pub use draw::*;
pub use geom::*;
pub use images::ImageSource;
pub use layout::{Align, Anchor, Track, stretch};
pub use motion::{Ease, Look, Tween};
pub use remote::Remote;
pub use render::{GlContent, GlLoader, GlTarget};
pub use scene::*;
pub use shader::{Material, Shader, Uniform};
pub use shortcut::{Shortcut, ShortcutId};
pub use signal::{Connection, Signal};
pub use text::*;
pub use theme::*;
pub use theme_file::ThemeError;
pub use ui::*;
pub use widget::*;
pub use widgets::*;

/// Any error that stops the application from opening its window.
pub type Error = Box<dyn std::error::Error>;
pub type Result<T = ()> = std::result::Result<T, Error>;

/// Everything most programs need: `use pleach::prelude::*;`
pub mod prelude {
    pub use crate::{scene, *};
}

/// Compiles the code in the README and the node reference, so that it stays correct.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

#[cfg(doctest)]
#[doc = include_str!("../docs/nodes.md")]
struct NodeReference;
