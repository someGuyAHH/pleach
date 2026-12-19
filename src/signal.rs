//! Typed signals.

use std::{any::Any, marker::PhantomData};

use slotmap::new_key_type;

use crate::ui::Ui;

new_key_type! {
    /// Returned by [`Ui::connect`]; pass it to [`Ui::disconnect`] to stop listening.
    pub struct Connection;
}

/// A signal that a widget of type `W` sends with arguments of type `A`.
///
/// Widgets declare them as constants:
///
/// ```
/// use pleach::prelude::*;
///
/// struct Dial;
/// impl Dial {
///     pub const TURNED: Signal<Dial, f32> = Signal::new("turned");
/// }
/// ```
pub struct Signal<W, A> {
    pub(crate) name: &'static str,
    types: PhantomData<fn(W) -> A>,
}

impl<W, A> Signal<W, A> {
    /// `name` must be unique among the signals of `W`.
    pub const fn new(name: &'static str) -> Self {
        Signal { name, types: PhantomData }
    }

    pub const fn name(&self) -> &'static str {
        self.name
    }
}

impl<W, A> Clone for Signal<W, A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<W, A> Copy for Signal<W, A> {}

pub(crate) type Handler = Box<dyn FnMut(&mut Ui, &dyn Any)>;
