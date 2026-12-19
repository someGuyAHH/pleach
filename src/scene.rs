//! Building nodes: directly, with extra settings, or as a whole tree through [`scene!`](crate::scene!).

use crate::{
    geom::Vec2,
    layout::{Align, Anchor},
    theme::StyleOverride,
    widget::{Handle, NodeId, Props, Widget},
};

/// A node and its children, not yet in a [`Ui`](crate::Ui). Usually written with [`scene!`](crate::scene!).
pub struct Scene {
    pub props: Props,
    pub widget: Box<dyn Widget>,
    pub children: Vec<Scene>,
}

/// Anything [`Ui::add`](crate::Ui::add) accepts.
pub trait IntoNode {
    type Handle: Copy + Into<NodeId>;
    fn into_scene(self) -> Scene;
    #[doc(hidden)]
    fn handle(id: NodeId) -> Self::Handle;
}

impl IntoNode for Scene {
    type Handle = NodeId;

    fn into_scene(self) -> Scene {
        self
    }

    fn handle(id: NodeId) -> NodeId {
        id
    }
}

impl<T: Widget> IntoNode for T {
    type Handle = Handle<T>;

    fn into_scene(self) -> Scene {
        Scene { props: Props::default(), widget: Box::new(self), children: Vec::new() }
    }

    fn handle(id: NodeId) -> Handle<T> {
        Handle::new(id)
    }
}

/// A widget together with its [`Props`]. Any [`Setup`] method turns a widget into one.
pub struct Node<T> {
    pub props: Props,
    pub widget: T,
}

impl<T: Widget> IntoNode for Node<T> {
    type Handle = Handle<T>;

    fn into_scene(self) -> Scene {
        Scene { props: self.props, widget: Box::new(self.widget), children: Vec::new() }
    }

    fn handle(id: NodeId) -> Handle<T> {
        Handle::new(id)
    }
}

/// Chained settings for a node: `Button::new("Save").variation("primary").h_expand(true)`.
///
/// Call the widget's own methods first, since these return a [`Node`] instead of the widget.
pub trait Setup: Sized {
    type Widget: Widget;
    fn into_node(self) -> Node<Self::Widget>;

    #[doc(hidden)]
    fn with(self, f: impl FnOnce(&mut Props)) -> Node<Self::Widget> {
        let mut n = self.into_node();
        f(&mut n.props);
        n
    }

    fn name(self, v: impl Into<String>) -> Node<Self::Widget> {
        self.with(|p| p.name = v.into())
    }

    fn variation(self, v: impl Into<String>) -> Node<Self::Widget> {
        self.with(|p| p.variation = v.into())
    }

    fn tooltip(self, v: impl Into<String>) -> Node<Self::Widget> {
        self.with(|p| p.tooltip = v.into())
    }

    fn h(self, v: Align) -> Node<Self::Widget> {
        self.with(|p| p.h = v)
    }

    fn v(self, v: Align) -> Node<Self::Widget> {
        self.with(|p| p.v = v)
    }

    fn h_expand(self, v: bool) -> Node<Self::Widget> {
        self.with(|p| p.h_expand = v)
    }

    fn v_expand(self, v: bool) -> Node<Self::Widget> {
        self.with(|p| p.v_expand = v)
    }

    fn stretch_ratio(self, v: f32) -> Node<Self::Widget> {
        self.with(|p| p.stretch_ratio = v)
    }

    fn min_size(self, v: impl Into<Vec2>) -> Node<Self::Widget> {
        self.with(|p| p.min_size = v.into())
    }

    fn anchor(self, v: Anchor, margin: f32) -> Node<Self::Widget> {
        self.with(|p| (p.anchor, p.anchor_margin) = (v, margin))
    }

    fn disabled(self, v: bool) -> Node<Self::Widget> {
        self.with(|p| p.disabled = v)
    }

    fn visible(self, v: bool) -> Node<Self::Widget> {
        self.with(|p| p.visible = v)
    }

    fn style(self, v: StyleOverride) -> Node<Self::Widget> {
        self.with(|p| p.style = v)
    }
}

impl<T: Widget> Setup for T {
    type Widget = T;

    fn into_node(self) -> Node<T> {
        Node { props: Props::default(), widget: self }
    }
}

impl<T: Widget> Setup for Node<T> {
    type Widget = T;

    fn into_node(self) -> Node<T> {
        self
    }
}

/// Describes a tree of nodes.
///
/// Each entry is either a setting (`name: value`) or a child (`Widget { ... }`). Settings are the
/// widget's own chained methods, such as `text` on a button, or any field of [`Props`].
/// `..iterator,` adds a child for every [`Scene`] it yields.
///
/// ```
/// use pleach::prelude::*;
///
/// let colors = ["Red", "Green", "Blue"];
/// let picker = scene! {
///     VBoxContainer {
///         name: "Picker",
///         Label { text: "Pick a colour", variation: "heading" }
///         ..colors.iter().map(|c| scene! { CheckBox { name: *c, text: *c } }),
///         HBoxContainer {
///             align: Align::End,
///             Button { name: "Save", text: "Save", variation: "primary" }
///         }
///     }
/// };
/// ```
#[macro_export]
macro_rules! scene {
    ($kind:ident { $($body:tt)* }) => {{
        #[allow(unused_mut)]
        let (mut widget, mut props, mut children) =
            (<$kind as ::core::default::Default>::default(), $crate::Props::default(), ::std::vec::Vec::<$crate::Scene>::new());
        $crate::scene!(@ widget props children $($body)*);
        $crate::Scene { props, widget: ::std::boxed::Box::new(widget), children }
    }};

    (@ $w:ident $p:ident $c:ident) => {};
    (@ $w:ident $p:ident $c:ident , $($rest:tt)*) => { $crate::scene!(@ $w $p $c $($rest)*); };

    // Children.
    (@ $w:ident $p:ident $c:ident $kind:ident { $($body:tt)* } $($rest:tt)*) => {
        $c.push($crate::scene!($kind { $($body)* }));
        $crate::scene!(@ $w $p $c $($rest)*);
    };
    (@ $w:ident $p:ident $c:ident .. $list:expr, $($rest:tt)*) => {
        $c.extend($list);
        $crate::scene!(@ $w $p $c $($rest)*);
    };
    (@ $w:ident $p:ident $c:ident .. $list:expr) => { $c.extend($list); };

    // Settings shared by all nodes.
    (@ $w:ident $p:ident $c:ident name : $v:expr $(, $($rest:tt)*)?) => { $crate::scene!(@set $w $p $c name $v; $($($rest)*)?); };
    (@ $w:ident $p:ident $c:ident visible : $v:expr $(, $($rest:tt)*)?) => { $crate::scene!(@plain $w $p $c visible $v; $($($rest)*)?); };
    (@ $w:ident $p:ident $c:ident disabled : $v:expr $(, $($rest:tt)*)?) => { $crate::scene!(@plain $w $p $c disabled $v; $($($rest)*)?); };
    (@ $w:ident $p:ident $c:ident h : $v:expr $(, $($rest:tt)*)?) => { $crate::scene!(@plain $w $p $c h $v; $($($rest)*)?); };
    (@ $w:ident $p:ident $c:ident v : $v:expr $(, $($rest:tt)*)?) => { $crate::scene!(@plain $w $p $c v $v; $($($rest)*)?); };
    (@ $w:ident $p:ident $c:ident h_expand : $v:expr $(, $($rest:tt)*)?) => { $crate::scene!(@plain $w $p $c h_expand $v; $($($rest)*)?); };
    (@ $w:ident $p:ident $c:ident v_expand : $v:expr $(, $($rest:tt)*)?) => { $crate::scene!(@plain $w $p $c v_expand $v; $($($rest)*)?); };
    (@ $w:ident $p:ident $c:ident stretch_ratio : $v:expr $(, $($rest:tt)*)?) => { $crate::scene!(@plain $w $p $c stretch_ratio $v; $($($rest)*)?); };
    (@ $w:ident $p:ident $c:ident min_size : $v:expr $(, $($rest:tt)*)?) => { $crate::scene!(@set $w $p $c min_size $v; $($($rest)*)?); };
    (@ $w:ident $p:ident $c:ident anchor : $v:expr $(, $($rest:tt)*)?) => { $crate::scene!(@plain $w $p $c anchor $v; $($($rest)*)?); };
    (@ $w:ident $p:ident $c:ident anchor_margin : $v:expr $(, $($rest:tt)*)?) => { $crate::scene!(@plain $w $p $c anchor_margin $v; $($($rest)*)?); };
    (@ $w:ident $p:ident $c:ident variation : $v:expr $(, $($rest:tt)*)?) => { $crate::scene!(@set $w $p $c variation $v; $($($rest)*)?); };
    (@ $w:ident $p:ident $c:ident tooltip : $v:expr $(, $($rest:tt)*)?) => { $crate::scene!(@set $w $p $c tooltip $v; $($($rest)*)?); };
    (@ $w:ident $p:ident $c:ident style : $v:expr $(, $($rest:tt)*)?) => { $crate::scene!(@plain $w $p $c style $v; $($($rest)*)?); };
    (@set $w:ident $p:ident $c:ident $field:ident $v:expr; $($rest:tt)*) => {
        $p.$field = ::core::convert::Into::into($v);
        $crate::scene!(@ $w $p $c $($rest)*);
    };

    (@plain $w:ident $p:ident $c:ident $field:ident $v:expr; $($rest:tt)*) => {
        $p.$field = $v;
        $crate::scene!(@ $w $p $c $($rest)*);
    };

    // Settings that belong to the widget.
    (@ $w:ident $p:ident $c:ident $field:ident : $v:expr $(, $($rest:tt)*)?) => {
        $w = $w.$field($v);
        $crate::scene!(@ $w $p $c $($($rest)*)?);
    };
}
