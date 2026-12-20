//! A place in the interface for the application's own OpenGL code.

use crate::{
    cx::Cx,
    draw::Painter,
    render::{GlContent, GlSurface},
    signal::Signal,
    widget::Widget,
};

/// Shows what a [`GlContent`] draws, such as a video or a 3D scene. Set a `min_size`, since it does
/// not ask for room by itself.
///
/// Call [`Ui::redraw_view`](crate::Ui::redraw_view) whenever there is a new frame.
#[derive(Debug)]
pub struct GlView {
    pub(crate) surface: GlSurface,
}

impl GlView {
    /// [`GlContent::setup`] returned an error, with this message.
    pub const FAILED: Signal<GlView, String> = Signal::new("failed");

    pub fn new(content: impl GlContent) -> Self {
        GlView { surface: GlSurface::new(content) }
    }
}

impl Widget for GlView {
    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        self.surface.0.node.set(cx.id());
        p.view(cx.rect(), &self.surface);
    }

    fn catches_mouse(&self) -> bool {
        false
    }
}
