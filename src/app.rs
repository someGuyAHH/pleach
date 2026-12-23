//! Opening a window and running the event loop.

use std::{
    collections::HashSet,
    num::NonZeroU32,
    path::PathBuf,
    time::{Duration, Instant},
};

use glutin::{
    config::ConfigTemplateBuilder,
    context::{ContextApi, ContextAttributesBuilder, GlProfile, PossiblyCurrentContext, Version},
    display::GetGlDisplay,
    prelude::*,
    surface::{Surface, SwapInterval, WindowSurface},
};
use glutin_winit::{DisplayBuilder, GlWindow};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize},
    event::{ElementState, Ime, KeyEvent, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{self, NamedKey, PhysicalKey},
    raw_window_handle::HasWindowHandle,
    window::{CursorIcon, Fullscreen, Window, WindowId},
};

use crate::{
    geom::{Color, Vec2, vec2},
    render::GlRenderer,
    theme::Theme,
    ui::{Clipboard, FileDrop, Input, Ui},
    widget::{Cursor, Key, KeyPress, Mods, MouseButton},
};

/// How often to check whether the window is minimised, as X11 sends no event for it.
const LOOK_EVERY: Duration = Duration::from_millis(250);

/// How often to ask where files from another program are, which no event tells either.
const FOLLOW_EVERY: Duration = Duration::from_millis(16);

/// How far one notch of a mouse wheel scrolls.
const WHEEL_STEP: f32 = 48.0;

/// An application with one window.
///
/// ```no_run
/// use pleach::prelude::*;
///
/// fn main() -> pleach::Result {
///     App::new("Hello").size(400, 200).run(|ui| {
///         let root = ui.root();
///         ui.add(root, Label::new("Hello"));
///     })
/// }
/// ```
pub struct App {
    title: String,
    size: Vec2,
    theme: Theme,
}

impl App {
    pub fn new(title: impl Into<String>) -> Self {
        App { title: title.into(), size: vec2(800.0, 600.0), theme: Theme::default() }
    }

    /// The initial size. The window never gets smaller than its content needs.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.size = vec2(width as f32, height as f32);
        self
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Builds the interface with `build`, then runs until the window closes.
    pub fn run(self, build: impl FnOnce(&mut Ui)) -> crate::Result {
        let event_loop = EventLoop::new()?;
        let mut ui = Ui::new();
        ui.set_clipboard(SystemClipboard(arboard::Clipboard::new().ok()));
        let desktop = Desktop::read();
        ui.set_system_dark(desktop.dark);
        ui.set_motion(desktop.motion);
        ui.set_theme(self.theme);
        ui.resize(self.size, 1.0);
        let proxy = event_loop.create_proxy();
        ui.on_wake(move || {
            // Only fails once the loop has ended, when there is nothing left to wake.
            proxy.send_event(()).ok();
        });
        build(&mut ui);
        if ui.quit {
            return Ok(());
        }
        let title = ui.title.take().unwrap_or(self.title);
        let mut runner = Runner {
            ui,
            title,
            size: self.size,
            screen: None,
            error: None,
            cursor: Cursor::Arrow,
            min: Vec2::ZERO,
            typing: false,
            pointer_hidden: false,
            fullscreen: Follow::default(),
            last_frame: None,
            next_frame: None,
            look_again: None,
            looked: None,
            files: FileEvents::default(),
            pointer: Pointer::default(),
        };
        event_loop.run_app(&mut runner)?;
        runner.error.map_or(Ok(()), Err)
    }
}

/// The window and everything needed to draw in it. Fields are dropped top to bottom.
struct Screen {
    renderer: GlRenderer,
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
    window: Window,
}

impl Screen {
    fn open(event_loop: &ActiveEventLoop, title: &str, size: Vec2, min: Vec2) -> crate::Result<Self> {
        let attributes = Window::default_attributes()
            .with_title(title)
            .with_inner_size(LogicalSize::new(size.x, size.y))
            .with_min_inner_size(LogicalSize::new(min.x, min.y))
            // Shown after the first frame is ready, so it never flashes empty.
            .with_visible(false);
        let (window, config) = DisplayBuilder::new().with_window_attributes(Some(attributes)).build(
            event_loop,
            ConfigTemplateBuilder::new(),
            // Shapes are antialiased by the shader, so multisampling would only cost time.
            |configs| configs.min_by_key(|c| c.num_samples()).expect("the driver offers no OpenGL config"),
        )?;
        let window = window.ok_or("no window was created")?;
        let display = config.display();
        let attributes = ContextAttributesBuilder::new()
            .with_profile(GlProfile::Core)
            .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
            .build(Some(window.window_handle()?.as_raw()));
        unsafe {
            let context = display.create_context(&config, &attributes)?;
            let surface =
                display.create_window_surface(&config, &window.build_surface_attributes(Default::default())?)?;
            let context = context.make_current(&surface)?;
            // Not every driver supports this, and nothing breaks without it.
            surface.set_swap_interval(&context, SwapInterval::Wait(NonZeroU32::MIN)).ok();
            let renderer = GlRenderer::from_loader(move |s| display.get_proc_address(s).cast())?;
            Ok(Screen { renderer, surface, context, window })
        }
    }
}

/// Fields are dropped top to bottom, so views are cleaned up while the application's data exists.
struct Runner {
    screen: Option<Screen>,
    ui: Ui,
    title: String,
    size: Vec2,
    error: Option<crate::Error>,
    cursor: Cursor,
    min: Vec2,
    typing: bool,
    pointer_hidden: bool,
    fullscreen: Follow,
    last_frame: Option<Instant>,
    /// When to draw again, if something moves and it is too early now.
    next_frame: Option<Instant>,
    /// When to check once more whether the window is minimised.
    look_again: Option<Instant>,
    looked: Option<Instant>,
    files: FileEvents,
    pointer: Pointer,
}

/// Puts the files of one drag back together, as winit sends an event for each.
#[derive(Default)]
struct FileEvents {
    /// Everything held over the window now, in order.
    over: Vec<PathBuf>,
    /// The same, to notice repeats: X11 sends all files again if the pointer moves on before the
    /// other program has answered.
    known: HashSet<PathBuf>,
    /// What the interface has not heard of yet.
    waiting: Vec<FileDrop>,
}

impl FileEvents {
    /// Takes the event if it is about files, and returns whether it was.
    fn take(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::HoveredFile(path) => {
                if self.known.insert(path.clone()) {
                    self.over.push(path.clone());
                    if !matches!(self.waiting.last(), Some(FileDrop::Hovered(_))) {
                        // Filled in once all of them are here.
                        self.waiting.push(FileDrop::Hovered(Vec::new()));
                    }
                }
            }
            WindowEvent::HoveredFileCancelled => {
                // X11 also sends this for things that are not files.
                if !self.over.is_empty() {
                    self.end_hover();
                    self.waiting.push(FileDrop::Left);
                }
            }
            WindowEvent::DroppedFile(path) => {
                self.end_hover();
                match self.waiting.last_mut() {
                    Some(FileDrop::Dropped(files)) => files.push(path.clone()),
                    _ => self.waiting.push(FileDrop::Dropped(vec![path.clone()])),
                }
            }
            _ => return false,
        }
        true
    }

    fn fill_in(&mut self) {
        if let Some(FileDrop::Hovered(files)) = self.waiting.last_mut() {
            files.clone_from(&self.over);
        }
    }

    fn end_hover(&mut self) {
        self.fill_in();
        self.over.clear();
        self.known.clear();
    }

    /// What has happened since the last call, in order.
    fn finish(&mut self) -> Vec<FileDrop> {
        self.fill_in();
        std::mem::take(&mut self.waiting)
    }
}

/// Keeps a setting in step with the window when either side can change it, and the window may take
/// a while to follow.
#[derive(Default)]
struct Follow {
    asked: bool,
    seen: bool,
}

impl Follow {
    /// Returns what both sides should agree on, and whether the window still has to be told.
    fn step(&mut self, wanted: bool, actual: bool) -> (bool, bool) {
        let tell = wanted != self.asked;
        let moved = std::mem::replace(&mut self.seen, actual) != actual;
        self.asked = if !tell && moved { actual } else { wanted };
        (self.asked, tell)
    }
}

impl Runner {
    fn fail(&mut self, event_loop: &ActiveEventLoop, e: crate::Error) {
        self.error.get_or_insert(e);
        event_loop.exit();
    }

    fn resized(&mut self) {
        if let Some(s) = &self.screen {
            let (size, scale) = (s.window.inner_size(), s.window.scale_factor() as f32);
            if let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) {
                s.surface.resize(&s.context, w, h);
                self.ui.resize(vec2(size.width as f32, size.height as f32) * (1.0 / scale), scale);
            }
        }
    }

    /// The smallest window the content fits in, in the window's own pixels rather than zoomed ones.
    fn window_min(&mut self) -> Vec2 {
        self.ui.min_size() * self.ui.zoom()
    }

    /// Tells the interface how large the window could get, which limits zooming in.
    fn measure_screen(&mut self) {
        let Some(s) = &self.screen else { return };
        let fixed = s.window.is_maximized() || s.window.fullscreen().is_some();
        let size = if fixed { Some(s.window.inner_size()) } else { s.window.current_monitor().map(|m| m.size()) };
        self.ui.screen = size.filter(|s| s.width > 0).map(|s| vec2(s.width as f32, s.height as f32));
    }

    fn draw(&mut self) -> crate::Result {
        let Some(s) = &mut self.screen else { return Ok(()) };
        let size = s.window.inner_size();
        if size.width > 0 && size.height > 0 {
            self.last_frame = Some(Instant::now());
            let (list, scale) = (self.ui.paint(), self.ui.scale());
            s.renderer.render(&list, &mut self.ui.text, (size.width, size.height), scale);
            s.window.pre_present_notify();
            s.surface.swap_buffers(&s.context)?;
            s.renderer.presented();
            self.ui.views_failed(s.renderer.take_failures());
            self.ui.shaders_failed(s.renderer.take_shader_failures());
        }
        Ok(())
    }

    /// Sets the smallest size of the window, and enlarges it if it is smaller than that now.
    fn grow_to(&mut self, min: Vec2) {
        let Some(s) = &self.screen else { return };
        s.window.set_min_inner_size(Some(LogicalSize::new(min.x, min.y)));
        let now = s.window.inner_size().to_logical::<f32>(s.window.scale_factor());
        let fixed = s.window.is_maximized() || s.window.fullscreen().is_some();
        if !fixed && (now.width < min.x - 0.5 || now.height < min.y - 0.5) {
            let size = LogicalSize::new(now.width.max(min.x), now.height.max(min.y));
            // Some platforms resize at once and send no event for it.
            if s.window.request_inner_size(size).is_some() {
                self.resized();
            }
        }
    }

    /// Finds out whether the window is minimised. Asking takes a moment, so this only does it after
    /// events that hint at it and, every now and then, while there is something to draw.
    fn check_minimized(&mut self) {
        let now = Instant::now();
        let due = self.look_again.is_some_and(|at| at <= now);
        let idle = !self.ui.needs_redraw() && !self.ui.is_minimized();
        if !due && (idle || self.looked.is_some_and(|last| now - last < LOOK_EVERY)) {
            return;
        }
        if due {
            self.look_again = None;
        }
        self.looked = Some(now);
        if let Some(s) = &self.screen {
            self.ui.input(Input::Minimized(s.window.is_minimized() == Some(true)));
        }
    }

    fn deliver_files(&mut self) {
        let drops = self.files.finish();
        if drops.is_empty() && self.files.over.is_empty() {
            return;
        }
        let at = self.screen.as_ref().and_then(|s| self.pointer.look(&s.window));
        let at = at.map(|at| at * (1.0 / self.ui.scale()));
        if let Some(at) = at {
            self.ui.input(Input::FilesAt(at));
        }
        for drop in drops {
            // The one before may have taken it away.
            if let (Some(at), false) = (at, drop == FileDrop::Left) {
                self.ui.input(Input::FilesAt(at));
            }
            self.ui.input(Input::FileDrop(drop));
        }
        if self.files.over.is_empty() {
            self.pointer = Pointer::default();
        }
    }

    /// Carries changes made by the interface over to the window.
    fn sync(&mut self, event_loop: &ActiveEventLoop) {
        if self.ui.quit {
            self.ui.request_close();
            return event_loop.exit();
        }
        self.check_minimized();
        let min = self.window_min();
        if min != self.min {
            self.min = min;
            self.grow_to(min);
        }
        let Some(s) = &mut self.screen else { return };
        s.renderer.clean_up_views();
        if let Some(t) = self.ui.title.take() {
            s.window.set_title(&t);
        }
        if std::mem::take(&mut self.ui.raise) && !raise_on_x11(&s.window) {
            s.window.set_minimized(false);
            s.window.focus_window();
        }
        let actual = s.window.fullscreen().is_some();
        let (fullscreen, tell) = self.fullscreen.step(self.ui.fullscreen, actual);
        self.ui.fullscreen = fullscreen;
        if tell {
            s.window.set_fullscreen(fullscreen.then_some(Fullscreen::Borderless(None)));
        }
        let hidden = self.ui.is_pointer_hidden();
        if hidden != self.pointer_hidden {
            self.pointer_hidden = hidden;
            s.window.set_cursor_visible(!hidden);
        }
        let cursor = self.ui.cursor();
        if cursor != self.cursor {
            self.cursor = cursor;
            s.window.set_cursor(match cursor {
                Cursor::Arrow => CursorIcon::Default,
                Cursor::Hand => CursorIcon::Pointer,
                Cursor::Text => CursorIcon::Text,
                Cursor::ResizeH => CursorIcon::ColResize,
                Cursor::ResizeV => CursorIcon::RowResize,
            });
        }
        let caret = self.ui.text_caret();
        if caret.is_some() != self.typing {
            self.typing = caret.is_some();
            s.window.set_ime_allowed(self.typing);
        }
        if let Some(c) = caret {
            let z = self.ui.zoom();
            s.window.set_ime_cursor_area(LogicalPosition::new(c.x * z, c.y * z), LogicalSize::new(c.w * z, c.h * z));
        }
        self.next_frame = None;
        if self.ui.needs_redraw() {
            // Drawing usually waits for the screen. Where it does not, such as behind other windows on
            // some drivers, an animation must not run as fast as the processor can go.
            let now = Instant::now();
            match self.last_frame.map(|last| last + shortest_frame(&s.window)).filter(|at| *at > now) {
                Some(at) if self.ui.is_moving() => self.next_frame = Some(at),
                _ => s.window.request_redraw(),
            }
        }
    }
}

impl ApplicationHandler for Runner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.screen.is_some() {
            return;
        }
        self.min = self.window_min();
        match Screen::open(event_loop, &self.title, self.size.max(self.min), self.min) {
            Ok(s) => {
                if let Some(t) = s.window.theme() {
                    self.ui.set_system_dark(t == winit::window::Theme::Dark);
                }
                self.screen = Some(s);
                self.resized();
                if let Err(e) = self.draw() {
                    return self.fail(event_loop, e);
                }
                if let Some(s) = &self.screen {
                    s.window.set_visible(true);
                    s.window.request_redraw();
                }
            }
            Err(e) => self.fail(event_loop, e),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        // The files of one drag come right after each other, so the next event of another kind, or the
        // end of the batch, means that they are all here.
        if self.files.take(&event) {
            return;
        }
        self.ui.tick(Instant::now());
        self.deliver_files();
        let scale = self.ui.scale();
        match event {
            WindowEvent::CloseRequested => {
                if self.ui.request_close() {
                    return event_loop.exit();
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.draw() {
                    self.fail(event_loop, e);
                }
                return;
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.resized(),
            WindowEvent::Focused(_) | WindowEvent::Occluded(_) => {
                if let WindowEvent::Focused(focus) = event {
                    self.ui.input(if focus { Input::FocusGained } else { Input::FocusLost });
                }
                // The state of the window may follow a moment after the event.
                self.looked = None;
                self.look_again = Some(Instant::now() + LOOK_EVERY);
            }
            WindowEvent::ThemeChanged(t) => self.ui.set_system_dark(t == winit::window::Theme::Dark),
            WindowEvent::CursorMoved { position, .. } => {
                self.ui.input(Input::PointerMoved(vec2(position.x as f32 / scale, position.y as f32 / scale)));
            }
            WindowEvent::CursorLeft { .. } => self.ui.input(Input::PointerLeft),
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    winit::event::MouseButton::Left => MouseButton::Left,
                    winit::event::MouseButton::Right => MouseButton::Right,
                    winit::event::MouseButton::Middle => MouseButton::Middle,
                    _ => return,
                };
                self.ui.input(if state.is_pressed() { Input::Pressed(button) } else { Input::Released(button) });
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.ui.input(Input::Scrolled(match delta {
                    MouseScrollDelta::LineDelta(x, y) => vec2(x, y) * -WHEEL_STEP,
                    MouseScrollDelta::PixelDelta(p) => vec2(p.x as f32, p.y as f32) * (-1.0 / scale),
                }));
            }
            WindowEvent::ModifiersChanged(m) => self.ui.input(Input::Mods(mods(m.state()))),
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } if event.state == ElementState::Pressed => {
                let k = key_press(&event, self.ui.mods());
                if k.mods.ctrl {
                    self.measure_screen();
                }
                self.ui.input(Input::Key(k));
            }
            WindowEvent::Ime(Ime::Commit(text)) => self.ui.input(Input::Text(text)),
            _ => return,
        }
        self.sync(event_loop);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.ui.tick(Instant::now());
        self.deliver_files();
        self.sync(event_loop);
        let follow = (!self.files.over.is_empty()).then(|| Instant::now() + FOLLOW_EVERY);
        let next = self.ui.next_tick().into_iter().chain(self.next_frame).chain(self.look_again).chain(follow).min();
        event_loop.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.ui.inbox.close();
        self.screen = None;
    }
}

/// Asks an X11 window manager to activate the window because the user wants it, as a taskbar would.
/// What winit sends instead carries no time, and KWin then leaves other windows in front. Returns
/// `false` if this is not X11 or did not work.
#[cfg(all(unix, not(target_os = "macos")))]
fn raise_on_x11(window: &Window) -> bool {
    use x11rb::{
        connection::Connection,
        protocol::xproto::{ClientMessageEvent, ConnectionExt, EventMask},
    };
    let Some(id) = x11_id(window) else { return false };
    let send = || -> crate::Result {
        let (x, screen) = x11rb::connect(None)?;
        let root = x.setup().roots[screen].root;
        let kind = x.intern_atom(false, b"_NET_ACTIVE_WINDOW")?.reply()?.atom;
        // 2 stands for a direct request by the user.
        let message = ClientMessageEvent::new(32, id, kind, [2, 0, 0, 0, 0]);
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        x.send_event(false, root, mask, message)?.check()?;
        Ok(())
    };
    send().is_ok()
}

#[cfg(not(all(unix, not(target_os = "macos"))))]
fn raise_on_x11(_: &Window) -> bool {
    false
}

#[cfg(all(unix, not(target_os = "macos")))]
fn x11_id(window: &Window) -> Option<u32> {
    use winit::raw_window_handle::RawWindowHandle;
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(h) => Some(h.window as u32),
        RawWindowHandle::Xcb(h) => Some(h.window.get()),
        _ => None,
    }
}

/// Asks X11 for the pointer. While another program drags something, no event tells where it is.
#[cfg(all(unix, not(target_os = "macos")))]
#[derive(Default)]
struct Pointer(Option<x11rb::rust_connection::RustConnection>);

#[cfg(all(unix, not(target_os = "macos")))]
impl Pointer {
    /// Where in the window it is, in physical pixels.
    fn look(&mut self, window: &Window) -> Option<Vec2> {
        use x11rb::protocol::xproto::ConnectionExt;
        let id = x11_id(window)?;
        if self.0.is_none() {
            self.0 = x11rb::connect(None).ok().map(|(x, _)| x);
        }
        let at = self.0.as_ref()?.query_pointer(id).ok()?.reply().ok()?;
        at.same_screen.then(|| vec2(f32::from(at.win_x), f32::from(at.win_y)))
    }
}

#[cfg(not(all(unix, not(target_os = "macos"))))]
#[derive(Default)]
struct Pointer;

#[cfg(not(all(unix, not(target_os = "macos"))))]
impl Pointer {
    fn look(&mut self, _: &Window) -> Option<Vec2> {
        None
    }
}

/// Three quarters of the time the screen shows a frame, which leaves room for frames that start late.
fn shortest_frame(window: &Window) -> Duration {
    let rate = window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).unwrap_or(60_000);
    Duration::from_secs_f64(750.0 / f64::from(rate.max(1_000)))
}

fn mods(m: keyboard::ModifiersState) -> Mods {
    let ctrl = if cfg!(target_os = "macos") { m.super_key() } else { m.control_key() };
    Mods { shift: m.shift_key(), ctrl, alt: m.alt_key() }
}

fn key_press(e: &KeyEvent, mods: Mods) -> KeyPress {
    let key = match &e.logical_key {
        keyboard::Key::Named(n) => named_key(*n),
        keyboard::Key::Character(c) => {
            let c = c.chars().next().map_or('\0', |c| c.to_lowercase().next().unwrap_or(c));
            Key::Char(if mods.ctrl && !c.is_ascii() { latin_key(e).unwrap_or(c) } else { c })
        }
        _ => Key::Other,
    };
    KeyPress { key, mods, text: e.text.as_ref().map(ToString::to_string), repeat: e.repeat }
}

fn named_key(n: NamedKey) -> Key {
    match n {
        NamedKey::Space => Key::Space,
        NamedKey::Enter => Key::Enter,
        NamedKey::Escape => Key::Escape,
        NamedKey::Tab => Key::Tab,
        NamedKey::Backspace => Key::Backspace,
        NamedKey::Delete => Key::Delete,
        NamedKey::ArrowLeft => Key::Left,
        NamedKey::ArrowRight => Key::Right,
        NamedKey::ArrowUp => Key::Up,
        NamedKey::ArrowDown => Key::Down,
        NamedKey::Home => Key::Home,
        NamedKey::End => Key::End,
        NamedKey::PageUp => Key::PageUp,
        NamedKey::PageDown => Key::PageDown,
        NamedKey::ContextMenu => Key::Menu,
        NamedKey::MediaPlayPause | NamedKey::MediaPlay | NamedKey::MediaPause => Key::PlayPause,
        NamedKey::MediaStop => Key::Stop,
        NamedKey::MediaTrackNext => Key::NextTrack,
        NamedKey::MediaTrackPrevious => Key::PreviousTrack,
        NamedKey::AudioVolumeUp => Key::VolumeUp,
        NamedKey::AudioVolumeDown => Key::VolumeDown,
        NamedKey::AudioVolumeMute => Key::Mute,
        n => format!("{n:?}").strip_prefix('F').and_then(|d| d.parse().ok()).map_or(Key::Other, Key::F),
    }
}

/// The letter or digit on this key of a US keyboard, so Ctrl+C works on layouts without a C.
fn latin_key(e: &KeyEvent) -> Option<char> {
    let PhysicalKey::Code(code) = e.physical_key else { return None };
    let name = format!("{code:?}");
    let key = name.strip_prefix("Key").or_else(|| name.strip_prefix("Digit"))?;
    key.chars().next().map(|c| c.to_ascii_lowercase())
}

struct SystemClipboard(Option<arboard::Clipboard>);

impl Clipboard for SystemClipboard {
    fn get(&mut self) -> Option<String> {
        self.0.as_mut()?.get_text().ok()
    }

    fn set(&mut self, text: &str) {
        if let Some(c) = &mut self.0 {
            // There is nobody to report a failed copy to, and the next one may work.
            c.set_text(text).ok();
        }
    }
}

/// What the settings of KDE or GTK say, since X11 has no way to ask for it. Platforms that know
/// whether the desktop is dark override that once the window is open.
struct Desktop {
    dark: bool,
    motion: bool,
}

impl Desktop {
    fn read() -> Self {
        let home = || Some(PathBuf::from(std::env::var_os("HOME")?).join(".config"));
        let Some(config) = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(home) else {
            return Desktop { dark: false, motion: true };
        };
        let read = |file: &str| std::fs::read_to_string(config.join(file)).unwrap_or_default();
        let kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE"));
        let text = read(if kde { "kdeglobals" } else { "gtk-3.0/settings.ini" });
        if kde {
            Desktop { dark: kde_is_dark(&text), motion: kde_has_motion(&text) }
        } else {
            Desktop { dark: gtk_is_dark(&text), motion: gtk_has_motion(&text) }
        }
    }
}

fn ini_value<'a>(text: &'a str, section: &str, key: &str) -> Option<&'a str> {
    text.lines()
        .map(str::trim)
        .skip_while(|l| *l != section)
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .find_map(|l| l.strip_prefix(key)?.trim_start().strip_prefix('='))
        .map(str::trim)
}

fn kde_is_dark(text: &str) -> bool {
    if let Some(v) = ini_value(text, "[Colors:Window]", "BackgroundNormal") {
        let rgb: Vec<u8> = v.split(',').filter_map(|n| n.trim().parse().ok()).collect();
        if let [r, g, b, ..] = rgb[..] {
            return Color::rgb(r, g, b).luminance() < 0.2;
        }
    }
    ini_value(text, "[General]", "ColorScheme").is_some_and(|s| s.to_lowercase().contains("dark"))
}

fn gtk_is_dark(text: &str) -> bool {
    let get = |k| ini_value(text, "[Settings]", k).unwrap_or_default().to_lowercase();
    matches!(get("gtk-application-prefer-dark-theme").as_str(), "1" | "true") || get("gtk-theme-name").contains("dark")
}

fn kde_has_motion(text: &str) -> bool {
    ini_value(text, "[KDE]", "AnimationDurationFactor").and_then(|v| v.parse::<f32>().ok()) != Some(0.0)
}

fn gtk_has_motion(text: &str) -> bool {
    !matches!(ini_value(text, "[Settings]", "gtk-enable-animations"), Some("0" | "false"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_window_is_told_once_and_its_own_changes_are_taken_over() {
        let mut f = Follow::default();
        assert_eq!(f.step(false, false), (false, false));
        assert_eq!(f.step(true, false), (true, true));
        assert_eq!(f.step(true, false), (true, false), "still on its way");
        assert_eq!(f.step(true, true), (true, false));
        assert_eq!(f.step(true, false), (false, false), "the desktop took it out of fullscreen");
        assert_eq!(f.step(true, false), (true, true), "and it can be asked for again");
        assert_eq!(f.step(false, true), (false, true));
        assert_eq!(f.step(false, false), (false, false));
    }

    fn hover(path: &str) -> WindowEvent {
        WindowEvent::HoveredFile(path.into())
    }

    fn drop(path: &str) -> WindowEvent {
        WindowEvent::DroppedFile(path.into())
    }

    fn paths(paths: &[&str]) -> Vec<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    /// What the interface hears after one batch of events.
    fn batch(files: &mut FileEvents, events: &[WindowEvent]) -> Vec<FileDrop> {
        assert!(events.iter().all(|e| files.take(e)));
        files.finish()
    }

    #[test]
    fn files_of_one_drag_arrive_together_and_in_order() {
        let mut f = FileEvents::default();
        assert_eq!(batch(&mut f, &[hover("b"), hover("a")]), [FileDrop::Hovered(paths(&["b", "a"]))]);
        assert_eq!(batch(&mut f, &[]), []);
        assert_eq!(batch(&mut f, &[drop("b"), drop("a")]), [FileDrop::Dropped(paths(&["b", "a"]))]);
        assert_eq!(batch(&mut f, &[]), []);
        assert!(!f.take(&WindowEvent::Focused(true)));
    }

    #[test]
    fn files_that_come_late_are_added_and_repeats_are_not() {
        let mut f = FileEvents::default();
        assert_eq!(batch(&mut f, &[hover("a"), hover("a")]), [FileDrop::Hovered(paths(&["a"]))]);
        assert_eq!(batch(&mut f, &[hover("a")]), []);
        assert_eq!(batch(&mut f, &[hover("a"), hover("b")]), [FileDrop::Hovered(paths(&["a", "b"]))]);
    }

    #[test]
    fn leaving_only_counts_after_files_were_there() {
        let mut f = FileEvents::default();
        let left = WindowEvent::HoveredFileCancelled;
        assert_eq!(batch(&mut f, std::slice::from_ref(&left)), []);
        assert_eq!(batch(&mut f, &[hover("a")]).len(), 1);
        assert_eq!(batch(&mut f, &[left.clone(), left.clone()]), [FileDrop::Left]);
        assert_eq!(batch(&mut f, &[hover("a")]), [FileDrop::Hovered(paths(&["a"]))], "a new drag starts afresh");
        assert_eq!(batch(&mut f, &[drop("a"), left]), [FileDrop::Dropped(paths(&["a"]))]);
    }

    #[test]
    fn drags_in_the_same_batch_stay_apart() {
        let mut f = FileEvents::default();
        let left = WindowEvent::HoveredFileCancelled;
        let events =
            [hover("a"), left, hover("b"), hover("c"), drop("b"), drop("c"), hover("d"), drop("d"), hover("e")];
        let expected = [
            FileDrop::Hovered(paths(&["a"])),
            FileDrop::Left,
            FileDrop::Hovered(paths(&["b", "c"])),
            FileDrop::Dropped(paths(&["b", "c"])),
            FileDrop::Hovered(paths(&["d"])),
            FileDrop::Dropped(paths(&["d"])),
            FileDrop::Hovered(paths(&["e"])),
        ];
        assert_eq!(batch(&mut f, &events), expected);
    }

    #[test]
    fn media_and_function_keys_have_names() {
        for n in [NamedKey::MediaPlay, NamedKey::MediaPause, NamedKey::MediaPlayPause] {
            assert_eq!(named_key(n), Key::PlayPause);
        }
        assert_eq!(named_key(NamedKey::MediaTrackNext), Key::NextTrack);
        assert_eq!(named_key(NamedKey::AudioVolumeMute), Key::Mute);
        assert_eq!(named_key(NamedKey::F11), Key::F(11));
        assert_eq!(named_key(NamedKey::MediaFastForward), Key::Other);
    }

    #[test]
    fn reads_whether_the_desktop_wants_motion() {
        assert!(kde_has_motion("") && gtk_has_motion(""));
        assert!(kde_has_motion("[KDE]\nAnimationDurationFactor=0.5\n"));
        assert!(!kde_has_motion("[General]\nx=1\n[KDE]\nAnimationDurationFactor=0\n"));
        assert!(gtk_has_motion("[Settings]\ngtk-enable-animations=true"));
        assert!(!gtk_has_motion("[Settings]\ngtk-enable-animations=false"));
    }

    #[test]
    fn reads_the_desktop_colour_scheme() {
        assert!(kde_is_dark("[Colors:Window]\nBackgroundNormal=32,35,38\n"));
        assert!(!kde_is_dark("[Colors:Window]\nBackgroundNormal=239,240,241\n[General]\nColorScheme=BreezeDark\n"));
        assert!(kde_is_dark("[General]\nColorScheme=BreezeDark\n"));
        assert!(!kde_is_dark(""));
        assert!(gtk_is_dark("[Settings]\ngtk-application-prefer-dark-theme = true"));
        assert!(gtk_is_dark("[Settings]\ngtk-theme-name=Adwaita-dark"));
        assert!(!gtk_is_dark("[Settings]\ngtk-theme-name=Adwaita"));
    }
}
