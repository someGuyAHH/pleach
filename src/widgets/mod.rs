//! The built-in widgets. They use the same [`Widget`](crate::Widget) trait as your own.

mod buttons;
mod containers;
mod display;
mod gl_view;
mod lists;
mod ranges;
mod scroll;
mod text_edit;
mod text_field;
mod virtual_list;

pub use buttons::{Button, CheckBox, OptionButton, Switch};
pub use containers::{
    BoxContainer, CenterContainer, Control, FlowContainer, GridContainer, HBoxContainer, HSplitContainer,
    MarginContainer, PanelContainer, ScrollContainer, SplitContainer, TabContainer, VBoxContainer, VSplitContainer,
};
pub use display::{ColorRect, HSeparator, IconRect, ImageFit, Label, ProgressBar, Separator, TextureRect, VSeparator};
pub use gl_view::GlView;
pub use lists::{ItemList, PopupMenu};
pub use ranges::{HSlider, Slider, SpinBox, VSlider};
pub use text_edit::TextEdit;
pub use text_field::LineEdit;
pub(crate) use virtual_list::{DRAG_DISTANCE, Row};
pub use virtual_list::{Dragged, DroppedOnto, RowMenu, RowsDropped, RowsMoved, VirtualList};

/// Generates the three accessors every plain setting has: a chained one for building
/// (`value(v)`), one for changing it later (`set_value(v)`) and one for reading it (`get_value()`).
/// Entries marked `into` accept anything convertible and are read by reference.
macro_rules! settings {
    () => {};
    ($(#[$doc:meta])* into $field:ident: $ty:ty, $set:ident, $get:ident; $($rest:tt)*) => {
        $(#[$doc])*
        pub fn $field(mut self, v: impl Into<$ty>) -> Self {
            self.$field = v.into();
            self
        }

        pub fn $set(&mut self, v: impl Into<$ty>) {
            self.$field = v.into();
        }

        pub fn $get(&self) -> &$ty {
            &self.$field
        }

        settings! { $($rest)* }
    };
    ($(#[$doc:meta])* $field:ident: $ty:ty, $set:ident, $get:ident; $($rest:tt)*) => {
        $(#[$doc])*
        pub fn $field(mut self, v: $ty) -> Self {
            self.$field = v;
            self
        }

        pub fn $set(&mut self, v: $ty) {
            self.$field = v;
        }

        pub fn $get(&self) -> $ty {
            self.$field
        }

        settings! { $($rest)* }
    };
}
pub(crate) use settings;

/// Whether a key press activates a focused button.
pub(crate) fn activates(k: &crate::widget::KeyPress) -> bool {
    use crate::widget::Key;
    matches!(k.key, Key::Enter | Key::Space) && !k.mods.ctrl && !k.mods.alt && !k.repeat
}
