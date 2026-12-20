//! The trait every widget implements, and the events it can receive.

use std::{any::Any, marker::PhantomData};

use slotmap::new_key_type;

use crate::{
    cx::Cx,
    draw::Painter,
    geom::{Rect, Vec2},
    layout::{Align, Anchor},
    theme::StyleOverride,
};

new_key_type! {
    /// Identifies a node of any type.
    pub struct NodeId;
}

/// Identifies a node whose widget is a `T`. Copy it freely; it stays valid until the node is removed.
pub struct Handle<T> {
    pub(crate) id: NodeId,
    kind: PhantomData<fn() -> T>,
}

impl<T> Handle<T> {
    pub(crate) fn new(id: NodeId) -> Self {
        Handle { id, kind: PhantomData }
    }

    pub fn id(self) -> NodeId {
        self.id
    }
}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Handle<T> {}

impl<T> PartialEq for Handle<T> {
    fn eq(&self, o: &Self) -> bool {
        self.id == o.id
    }
}

impl<T> Eq for Handle<T> {}

impl<T> std::fmt::Debug for Handle<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Handle<{}>({:?})", short_type_name::<T>(), self.id)
    }
}

impl<T> From<Handle<T>> for NodeId {
    fn from(h: Handle<T>) -> NodeId {
        h.id
    }
}

pub(crate) fn short_type_name<T: ?Sized>() -> &'static str {
    let full = std::any::type_name::<T>();
    let head = full.split('<').next().unwrap_or(full);
    head.rsplit("::").next().unwrap_or(full)
}

/// Settings every node has, whatever its widget.
#[derive(Clone, Debug, PartialEq)]
pub struct Props {
    /// Used by [`Ui::get`](crate::Ui::get), and as the title of a tab.
    pub name: String,
    /// Hidden nodes take no space.
    pub visible: bool,
    /// Disabled nodes and everything inside them ignore the user.
    pub disabled: bool,
    /// How the node sits in its slot, sideways and downwards.
    pub h: Align,
    pub v: Align,
    /// Whether the slot itself grows to take spare room.
    pub h_expand: bool,
    pub v_expand: bool,
    /// Share of the spare room compared with other expanding siblings.
    pub stretch_ratio: f32,
    pub min_size: Vec2,
    /// Where the node sits when its parent is a [`Control`](crate::Control) rather than a container.
    pub anchor: Anchor,
    /// Distance from the edges `anchor` touches.
    pub anchor_margin: f32,
    /// A named theme variation such as `primary`.
    pub variation: String,
    pub tooltip: String,
    /// Changes to the theme's style for this node only.
    pub style: StyleOverride,
}

impl Default for Props {
    fn default() -> Self {
        Props {
            name: String::new(),
            visible: true,
            disabled: false,
            h: Align::Fill,
            v: Align::Fill,
            h_expand: false,
            v_expand: false,
            stretch_ratio: 1.0,
            min_size: Vec2::ZERO,
            anchor: Anchor::TopLeft,
            anchor_margin: 0.0,
            variation: String::new(),
            tooltip: String::new(),
            style: StyleOverride::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

/// Modifier keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub shift: bool,
    /// Ctrl, or Command on macOS.
    pub ctrl: bool,
    pub alt: bool,
}

impl Mods {
    pub const NONE: Mods = Mods { shift: false, ctrl: false, alt: false };
    pub const SHIFT: Mods = Mods { shift: true, ..Mods::NONE };
    pub const CTRL: Mods = Mods { ctrl: true, ..Mods::NONE };
    pub const ALT: Mods = Mods { alt: true, ..Mods::NONE };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// A key that types something, in lower case.
    Char(char),
    Space,
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    F(u8),
    /// The key that opens the menu of whatever has focus.
    Menu,
    /// The play key, the pause key and the one that does both.
    PlayPause,
    Stop,
    NextTrack,
    PreviousTrack,
    VolumeUp,
    VolumeDown,
    Mute,
    Other,
}

impl Key {
    /// Whether this is one of the keys for music and volume.
    pub fn is_media(self) -> bool {
        use Key::*;
        matches!(self, PlayPause | Stop | NextTrack | PreviousTrack | VolumeUp | VolumeDown | Mute)
    }
}

/// A key press. Holding a key sends repeats.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyPress {
    pub key: Key,
    pub mods: Mods,
    /// What the key types, if anything.
    pub text: Option<String>,
    pub repeat: bool,
}

/// What happened to a widget. Positions are in window coordinates and match
/// [`Cx::rect`], also while the node has a [`Look`](crate::Look).
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Enter,
    Leave,
    /// Returning `true` captures the pointer until the button is released.
    Press {
        pos: Vec2,
        button: MouseButton,
        clicks: u32,
        mods: Mods,
    },
    Move {
        pos: Vec2,
    },
    Release {
        pos: Vec2,
        button: MouseButton,
        inside: bool,
    },
    /// Scrolling, in pixels. Positive `y` moves towards the end.
    Wheel {
        delta: Vec2,
        mods: Mods,
    },
    Key(KeyPress),
    /// Text from an input method.
    Text(String),
    Focus {
        by_keyboard: bool,
    },
    Blur,
    /// Something inside should be scrolled into view.
    Reveal(Rect),
}

impl Event {
    /// Where the pointer is, for the events that say so.
    pub(crate) fn pos_mut(&mut self) -> Option<&mut Vec2> {
        match self {
            Event::Press { pos, .. } | Event::Move { pos } | Event::Release { pos, .. } => Some(pos),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Arrow,
    Hand,
    Text,
    ResizeH,
    ResizeV,
}

/// Behaviour of a node. Everything has a default, so implement only what you need.
///
/// ```
/// use pleach::prelude::*;
///
/// /// A box that counts its clicks.
/// #[derive(Default)]
/// struct Counter { clicks: u32 }
///
/// impl Widget for Counter {
///     fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
///         vec2(80.0, cx.theme().control_height)
///     }
///
///     fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
///         let style = cx.style(Part::Button, cx.state());
///         p.style(cx.rect(), &style);
///         cx.draw_text(p, &self.clicks.to_string(), cx.rect(), &style, Align::Center);
///     }
///
///     fn event(&mut self, cx: &mut Cx, event: &Event) -> bool {
///         if let Event::Press { .. } = event {
///             self.clicks += 1;
///             cx.redraw();
///             return true;
///         }
///         false
///     }
/// }
/// ```
#[allow(unused_variables)]
pub trait Widget: Any {
    /// The smallest size that works. Containers ask their children with [`Cx::min_of`].
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        Vec2::ZERO
    }

    /// Gives each child its rectangle with [`Cx::place`]. Children left out are hidden.
    fn arrange(&mut self, cx: &mut Cx) {
        for child in cx.children() {
            cx.place_anchored(child);
        }
    }

    /// Draws the node, under its children. Not called while the node is scrolled out of sight.
    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {}

    /// Like `draw`, but on top of the children.
    fn draw_over(&mut self, cx: &mut Cx, p: &mut Painter) {}

    /// Returns `true` if the event was used. Unused presses, keys and scrolling go on to the parent.
    fn event(&mut self, cx: &mut Cx, event: &Event) -> bool {
        false
    }

    /// Whether Tab can land here.
    fn focusable(&self) -> bool {
        false
    }

    /// Whether the library draws an outline when the keyboard moves focus here.
    fn focus_ring(&self) -> bool {
        true
    }

    /// Whether children are cut off at this node's edges.
    fn clips(&self) -> bool {
        false
    }

    /// Return `false` to let the pointer through to whatever is behind.
    fn catches_mouse(&self) -> bool {
        true
    }

    fn cursor(&self, cx: &Cx, pos: Vec2) -> Cursor {
        Cursor::Arrow
    }

    /// Where typed text will appear, for widgets that accept it. Input methods open next to it.
    fn text_caret(&self, cx: &mut Cx) -> Option<Rect> {
        None
    }
}
