//! The node tree: ownership, layout, input routing, signals and painting.
//!
//! Nodes live in an arena. While a widget is running, it is taken out of its slot, so it can hold
//! `&mut self` and still reach the rest of the tree through [`Cx`].

use std::{
    any::{Any, TypeId},
    collections::{HashMap, VecDeque},
    ops::{Index, IndexMut},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use slotmap::{SlotMap, new_key_type};

mod rows;

pub(crate) use self::rows::Place;
use self::rows::{Drag, Draggable};
use crate::{
    cx::Cx,
    draw::{DrawList, Painter},
    fonts::{Found, Wanted},
    geom::{Color, Rect, Vec2, vec2},
    images::{ImageSource, Images, Picture},
    motion::{Look, OnFrame, Placement, Running, Smooth, Tween, Value},
    remote::{Inbox, Remote},
    scene::{IntoNode, Scene},
    shader::Shader,
    shortcut::{Shortcut, ShortcutId},
    signal::{Connection, Handler, Signal},
    text::TextSystem,
    theme::{Part, State, Theme},
    watch::WatchFn,
    widget::{Cursor, Event, Handle, Key, KeyPress, Mods, MouseButton, NodeId, Props, Widget, short_type_name},
    widgets::{GlView, TextureRect, VirtualList},
};

/// The signal behind [`Ui::on_pointer_over`]. No widget can declare one without a name.
const POINTER_OVER: &str = "";

/// Drawn over everything behind a dialog.
const BACKDROP: Color = Color::rgba(0, 0, 0, 115);

const TOOLTIP_DELAY: Duration = Duration::from_millis(600);
const BLINK: Duration = Duration::from_millis(530);
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

/// The keys an attached popup gets before the focused widget does.
const LIST_KEYS: [Key; 6] = [Key::Up, Key::Down, Key::PageUp, Key::PageDown, Key::Enter, Key::Escape];

/// The sizes Ctrl+Plus and Ctrl+Minus go through, the same as in web browsers.
const ZOOM_STEPS: [f32; 13] = [0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];

new_key_type! {
    /// Returned by [`Ui::after`] and [`Ui::every`].
    pub struct TimerId;
}

struct Node {
    props: Props,
    /// Empty only while the widget is running.
    widget: Option<Box<dyn Widget>>,
    /// Copied from the widget, so it can be asked while the widget is running.
    focusable: bool,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
    rect: Rect,
    /// The layout pass that last placed this node. Older than the current pass means hidden.
    placed: u64,
    min: Option<Vec2>,
    /// The width `min` was computed for, if it depends on one.
    assumed_width: Option<f32>,
    theme: Option<Rc<Theme>>,
    /// What its widget moves with [`Cx::smooth`].
    smooth: Vec<Smooth>,
}

struct Popup {
    root: NodeId,
    owner: NodeId,
    kind: PopupKind,
    restore_focus: Option<NodeId>,
}

#[derive(Clone, Copy, PartialEq)]
enum PopupKind {
    /// Opens next to a place in the window, and hides everything behind it from the pointer.
    Menu(Rect),
    /// Follows its owner, leaves focus alone and does not block the rest of the window.
    Attached,
    /// Sits in the middle and blocks everything behind it until it is closed.
    Dialog {
        /// Whether the first widget inside still has to get focus.
        enter: bool,
    },
}

impl Popup {
    fn is_attached(&self) -> bool {
        self.kind == PopupKind::Attached
    }

    fn is_dialog(&self) -> bool {
        matches!(self.kind, PopupKind::Dialog { .. })
    }
}

/// Returns whether the window may close.
type CloseFn = Box<dyn FnMut(&mut Ui) -> bool>;

type ShaderErrorFn = Box<dyn FnMut(&mut Ui, &Shader, &str)>;
type MinimizedFn = Box<dyn FnMut(&mut Ui, bool)>;
type FocusFn = Box<dyn FnMut(&mut Ui, bool)>;
type FileDropFn = Box<dyn FnMut(&mut Ui, &FileDrop)>;
type ShortcutFn = Box<dyn FnMut(&mut Ui)>;
/// Returns whether the timer goes on.
type TimerFn = Box<dyn FnMut(&mut Ui) -> bool>;

struct Timer {
    due: Instant,
    every: Option<Duration>,
    run: Option<TimerFn>,
}

enum Queued {
    Signal { from: NodeId, name: &'static str, args: Box<dyn Any> },
    Event(NodeId, Event),
    ClosePopup(NodeId),
    Shortcut(ShortcutId),
    Call(Box<dyn FnOnce(&mut Ui)>),
}

/// Raw input for a [`Ui`]. [`App`](crate::App) produces these; send them yourself to embed the
/// library in another event loop.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// In logical pixels: divide physical ones by [`Ui::scale`].
    PointerMoved(Vec2),
    PointerLeft,
    Pressed(MouseButton),
    Released(MouseButton),
    /// Whether the window is minimised.
    Minimized(bool),
    /// Another window has the keyboard now. This ends whatever the mouse was holding.
    FocusLost,
    /// The window has the keyboard now.
    FocusGained,
    /// How far, in logical pixels. Positive `y` moves towards the end.
    Scrolled(Vec2),
    Mods(Mods),
    Key(KeyPress),
    Text(String),
    /// Files from another program. Send those of one drag together.
    FileDrop(FileDrop),
    /// Where the pointer is while such files are held over the window. Send it before each
    /// [`Input::FileDrop`] too, or nothing if it is not known.
    FilesAt(Vec2),
}

/// What happens with files dragged over the window from another program. See [`Ui::on_file_drop`].
#[derive(Clone, Debug, PartialEq)]
pub enum FileDrop {
    /// Files are held over the window. All paths known so far.
    Hovered(Vec<PathBuf>),
    /// They were dragged away again.
    Left,
    /// They were let go. Everything dropped together arrives in one call.
    Dropped(Vec<PathBuf>),
}

/// Access to the system clipboard.
pub trait Clipboard {
    fn get(&mut self) -> Option<String>;
    fn set(&mut self, text: &str);
}

#[derive(Default)]
struct LocalClipboard(String);

impl Clipboard for LocalClipboard {
    fn get(&mut self) -> Option<String> {
        Some(self.0.clone())
    }

    fn set(&mut self, text: &str) {
        self.0 = text.into();
    }
}

/// Fills the window and holds whatever the application adds first.
struct Root;

impl Widget for Root {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        cx.largest_min()
    }

    fn arrange(&mut self, cx: &mut Cx) {
        for c in cx.children() {
            cx.place_in(c, cx.rect());
        }
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        p.fill(cx.rect(), cx.theme().palette.panel);
    }
}

/// The whole interface of one window.
///
/// Index it with a [`Handle`] to reach a widget: `ui[label].set_text("Done")`. Mutable access marks
/// the layout as out of date, so the window updates by itself.
pub struct Ui {
    nodes: SlotMap<NodeId, Node>,
    root: NodeId,
    popups: Vec<Popup>,
    theme: Rc<Theme>,
    system_dark: bool,
    pub(crate) text: TextSystem,
    pub(crate) images: Images,

    /// Size and scale of the window itself, before zooming.
    window: (Vec2, f32),
    zoom: f32,
    /// The most physical pixels the window can cover, if known. Zooming in stops there.
    pub(crate) screen: Option<Vec2>,
    /// Both include the zoom.
    size: Vec2,
    scale: f32,
    pass: u64,
    needs_layout: bool,
    needs_redraw: bool,

    pub(crate) hovered: Option<NodeId>,
    pub(crate) focused: Option<NodeId>,
    captured: Option<(NodeId, MouseButton)>,
    /// Lists that were placed and may need other rows.
    lists: Vec<NodeId>,
    /// Whether a row could not be built again because the pointer holds something in it.
    rows_wait: bool,
    drag: Option<Drag>,
    /// Whether it is known where in the window files from another program are.
    files_placed: bool,
    draggables: HashMap<NodeId, Draggable>,
    /// The draggable node that was pressed, and where.
    held: Option<(NodeId, Vec2)>,
    laying_out: bool,
    focus_by_keyboard: bool,
    pointer: Option<Vec2>,
    /// Nodes with an [`Ui::on_pointer_over`] handler, and what it was last told.
    watched: HashMap<NodeId, bool>,
    mods: Mods,
    last_press: Option<(Instant, Vec2, MouseButton, u32)>,
    hover_since: Instant,
    tooltip_shown: bool,

    handlers: SlotMap<Connection, Option<Handler>>,
    listeners: HashMap<(NodeId, &'static str), Vec<Connection>>,
    queue: VecDeque<Queued>,
    flushing: bool,
    timers: SlotMap<TimerId, Timer>,
    /// Only nodes that do not look the normal way.
    looks: HashMap<NodeId, Look>,
    /// Whether a look changed since the last frame.
    looks_changed: bool,
    tweens: Vec<Running>,
    on_frame: Vec<OnFrame>,
    motion: bool,
    minimized: bool,
    on_minimized: Option<MinimizedFn>,
    /// Whether the window has the focus, once that is known.
    window_focus: Option<bool>,
    on_focus: Option<FocusFn>,
    on_file_drop: Option<FileDropFn>,
    /// Whether the window should come to the front.
    pub(crate) raise: bool,
    /// Counts calls of [`Ui::paint`].
    frame: u64,
    /// Whether a widget was drawn on its way to another state in the last frame.
    smoothing: bool,
    /// Whether the last frame had a shader that uses the time, when that was, and the time for it.
    lively: Option<Instant>,
    shader_time: f64,
    on_shader_error: Option<ShaderErrorFn>,
    /// The newest last.
    shortcuts: Vec<(ShortcutId, Shortcut)>,
    shortcut_handlers: SlotMap<ShortcutId, Option<ShortcutFn>>,
    now: Instant,
    blink_start: Instant,
    blinking: bool,
    pub(crate) inbox: Inbox,
    pub(crate) files: Vec<Option<WatchFn>>,

    state: HashMap<TypeId, Box<dyn Any>>,
    pub(crate) clipboard: Box<dyn Clipboard>,
    pub(crate) title: Option<String>,
    pub(crate) quit: bool,
    pub(crate) fullscreen: bool,
    pointer_hidden: bool,
    /// How long the pointer rests before it hides, and when that began.
    pointer_rest: Option<Duration>,
    pointer_used: Instant,
    before_close: Option<CloseFn>,
}

impl Default for Ui {
    fn default() -> Self {
        Ui::new()
    }
}

impl Ui {
    /// An empty interface. Applications normally get one from [`App::run`](crate::App::run).
    pub fn new() -> Self {
        let now = Instant::now();
        let mut nodes = SlotMap::with_key();
        let root =
            nodes.insert(Node::new(Scene { props: Props::default(), widget: Box::new(Root), children: vec![] }, None));
        Ui {
            nodes,
            root,
            popups: Vec::new(),
            theme: Rc::new(Theme::default()),
            system_dark: false,
            text: TextSystem::default(),
            images: Images::new(),
            window: (vec2(640.0, 480.0), 1.0),
            zoom: 1.0,
            screen: None,
            size: vec2(640.0, 480.0),
            scale: 1.0,
            pass: 1,
            needs_layout: true,
            needs_redraw: true,
            hovered: None,
            focused: None,
            captured: None,
            lists: Vec::new(),
            rows_wait: false,
            drag: None,
            files_placed: false,
            draggables: HashMap::new(),
            held: None,
            laying_out: false,
            focus_by_keyboard: false,
            pointer: None,
            watched: HashMap::new(),
            mods: Mods::NONE,
            last_press: None,
            hover_since: now,
            tooltip_shown: false,
            handlers: SlotMap::with_key(),
            listeners: HashMap::new(),
            queue: VecDeque::new(),
            flushing: false,
            timers: SlotMap::with_key(),
            looks: HashMap::new(),
            looks_changed: false,
            tweens: Vec::new(),
            on_frame: Vec::new(),
            motion: true,
            minimized: false,
            on_minimized: None,
            window_focus: None,
            on_focus: None,
            on_file_drop: None,
            raise: false,
            frame: 0,
            smoothing: false,
            lively: None,
            shader_time: 0.0,
            on_shader_error: None,
            shortcuts: Vec::new(),
            shortcut_handlers: SlotMap::with_key(),
            now,
            blink_start: now,
            blinking: false,
            inbox: Inbox::new(),
            files: Vec::new(),
            state: HashMap::new(),
            clipboard: Box::new(LocalClipboard::default()),
            title: None,
            quit: false,
            fullscreen: false,
            pointer_hidden: false,
            pointer_rest: None,
            pointer_used: now,
            before_close: None,
        }
    }

    // ---- Building and walking the tree ----

    /// The node that fills the window. Give it one child, usually a container.
    pub fn root(&self) -> NodeId {
        self.root
    }

    /// Adds a widget, a configured [`Node`](crate::Node) or a whole [`scene!`](crate::scene!) as the last child of `parent`.
    pub fn add<N: IntoNode>(&mut self, parent: impl Into<NodeId>, node: N) -> N::Handle {
        self.insert(parent, usize::MAX, node)
    }

    /// Like [`Ui::add`], at a position among the existing children.
    pub fn insert<N: IntoNode>(&mut self, parent: impl Into<NodeId>, index: usize, node: N) -> N::Handle {
        let parent = parent.into();
        let id = self.grow(node.into_scene(), Some(parent));
        let siblings = &mut self.node_mut(parent).children;
        siblings.insert(index.min(siblings.len()), id);
        self.request_layout();
        N::handle(id)
    }

    fn grow(&mut self, mut scene: Scene, parent: Option<NodeId>) -> NodeId {
        let children = std::mem::take(&mut scene.children);
        let id = self.nodes.insert(Node::new(scene, parent));
        let children = children.into_iter().map(|c| self.grow(c, Some(id))).collect();
        self.nodes[id].children = children;
        id
    }

    /// Removes a node, everything inside it, and their signal connections.
    pub fn remove(&mut self, node: impl Into<NodeId>) {
        let id = node.into();
        assert!(id != self.root, "the root node cannot be removed");
        let Some(n) = self.nodes.get(id) else { return };
        if let Some(p) = n.parent {
            self.node_mut(p).children.retain(|c| *c != id);
        }
        let mut gone = vec![id];
        let mut i = 0;
        while i < gone.len() {
            gone.extend_from_slice(&self.nodes[gone[i]].children);
            i += 1;
        }
        for g in &gone {
            self.nodes.remove(*g);
        }
        let lost = |n: Option<NodeId>| n.filter(|n| !gone.contains(n));
        self.hovered = lost(self.hovered);
        self.focused = lost(self.focused);
        self.captured = self.captured.filter(|(n, _)| !gone.contains(n));
        self.drag = self.drag.take().filter(|d| !d.from().is_some_and(|from| gone.contains(&from)));
        self.draggables.retain(|n, _| !gone.contains(n));
        self.held = self.held.filter(|(n, _)| !gone.contains(n));
        self.watched.retain(|n, _| !gone.contains(n));
        self.looks.retain(|n, _| !gone.contains(n));
        self.tweens.retain(|t| !gone.contains(&t.node));
        let handlers = &mut self.handlers;
        self.listeners.retain(|(n, _), list| {
            let keep = !gone.contains(n);
            if !keep {
                list.iter().for_each(|c| drop(handlers.remove(*c)));
            }
            keep
        });
        let orphans: Vec<_> = self.popups.iter().filter(|p| gone.contains(&p.owner)).map(|p| p.root).collect();
        orphans.into_iter().for_each(|p| self.close_popup(p));
        self.request_layout();
    }

    /// Removes every child of a node.
    pub fn clear(&mut self, node: impl Into<NodeId>) {
        for c in self.children(node).to_vec() {
            self.remove(c);
        }
    }

    /// Moves a node to another position among its siblings.
    pub fn move_to(&mut self, node: impl Into<NodeId>, index: usize) {
        let id = node.into();
        if let Some(p) = self.node(id).parent {
            let siblings = &mut self.node_mut(p).children;
            siblings.retain(|c| *c != id);
            siblings.insert(index.min(siblings.len()), id);
            self.request_layout();
        }
    }

    /// Moves a node and everything inside it to another parent, as its last child. Handles, signal
    /// connections, focus and what the widgets remember all stay.
    ///
    /// Panics for the root, for an open popup, and if `parent` is the node itself or inside it.
    pub fn reparent(&mut self, node: impl Into<NodeId>, parent: impl Into<NodeId>) {
        let (id, parent) = (node.into(), parent.into());
        assert!(id != self.root, "the root node cannot be moved");
        let old = self.node(id).parent.expect("an open popup cannot be moved");
        self.node(parent);
        assert!(self.ancestors(parent).all(|n| n != id), "a node cannot be moved into itself");
        self.node_mut(old).children.retain(|c| *c != id);
        self.node_mut(parent).children.push(id);
        self.node_mut(id).parent = Some(parent);
        self.request_layout();
    }

    pub fn contains(&self, node: impl Into<NodeId>) -> bool {
        self.nodes.contains_key(node.into())
    }

    pub fn parent(&self, node: impl Into<NodeId>) -> Option<NodeId> {
        self.node(node.into()).parent
    }

    pub fn children(&self, node: impl Into<NodeId>) -> &[NodeId] {
        &self.node(node.into()).children
    }

    /// Finds a node by name inside `scope`, including `scope` itself.
    ///
    /// Panics if there is no such node or it holds another type of widget. Use [`Ui::find`] to check first.
    pub fn get<T: Widget>(&self, scope: impl Into<NodeId>, name: &str) -> Handle<T> {
        let Some(id) = self.find(scope, name) else { panic!("there is no node named {name:?} in this scene") };
        self.cast(id).unwrap_or_else(|| panic!("the node named {name:?} is not a {}", short_type_name::<T>()))
    }

    /// Finds a node of any type by name.
    pub fn find(&self, scope: impl Into<NodeId>, name: &str) -> Option<NodeId> {
        let id = scope.into();
        if self.node(id).props.name == name {
            return Some(id);
        }
        self.children(id).iter().find_map(|c| self.find(*c, name))
    }

    /// Turns an untyped id into a handle if its widget is a `T`.
    pub fn cast<T: Widget>(&self, node: impl Into<NodeId>) -> Option<Handle<T>> {
        let id = node.into();
        self.nodes.get(id)?.get::<T>().map(|_| Handle::new(id))
    }

    fn node(&self, id: NodeId) -> &Node {
        self.nodes.get(id).expect("this node has been removed")
    }

    fn node_mut(&mut self, id: NodeId) -> &mut Node {
        self.nodes.get_mut(id).expect("this node has been removed")
    }

    // ---- Node settings ----

    pub fn props(&self, node: impl Into<NodeId>) -> &Props {
        &self.node(node.into()).props
    }

    /// Settings shared by all nodes, such as size flags and the name.
    pub fn props_mut(&mut self, node: impl Into<NodeId>) -> &mut Props {
        self.request_layout();
        &mut self.node_mut(node.into()).props
    }

    pub fn show(&mut self, node: impl Into<NodeId>) {
        self.props_mut(node).visible = true;
    }

    /// Hides a node. Its container closes the gap.
    pub fn hide(&mut self, node: impl Into<NodeId>) {
        self.props_mut(node).visible = false;
    }

    pub fn set_disabled(&mut self, node: impl Into<NodeId>, disabled: bool) {
        self.props_mut(node).disabled = disabled;
    }

    /// Whether neither the node nor anything around it is disabled.
    pub fn is_enabled(&self, node: impl Into<NodeId>) -> bool {
        self.ancestors(node.into()).all(|n| !self.node(n).props.disabled)
    }

    /// The node itself, then its parent, and so on.
    fn ancestors(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        std::iter::successors(Some(id), |n| self.nodes.get(*n)?.parent)
    }

    /// Where the node is, in window coordinates. Empty if it is hidden.
    pub fn rect(&self, node: impl Into<NodeId>) -> Rect {
        let n = self.node(node.into());
        if n.placed == 0 { Rect::ZERO } else { n.rect }
    }

    /// Whether the node was part of the last layout.
    pub fn is_shown(&self, node: impl Into<NodeId>) -> bool {
        self.node(node.into()).placed == self.pass
    }

    // ---- Theme ----

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Replaces the theme of the whole window.
    pub fn set_theme(&mut self, mut theme: Theme) {
        theme.resolve(self.system_dark);
        self.theme = Rc::new(theme);
        self.skip_transitions();
        self.request_layout();
    }

    /// Gives one node and everything inside it a different theme.
    pub fn set_theme_for(&mut self, node: impl Into<NodeId>, mut theme: Theme) {
        theme.resolve(self.system_dark);
        self.node_mut(node.into()).theme = Some(Rc::new(theme));
        self.skip_transitions();
        self.request_layout();
    }

    /// The theme in effect at a node.
    pub fn theme_of(&self, node: impl Into<NodeId>) -> Rc<Theme> {
        self.ancestors(node.into()).find_map(|n| self.nodes.get(n)?.theme.clone()).unwrap_or_else(|| self.theme.clone())
    }

    /// Tells themes in [`ColorMode::System`](crate::ColorMode::System) which palette the desktop uses.
    pub fn set_system_dark(&mut self, dark: bool) {
        if self.system_dark != dark {
            self.system_dark = dark;
            let nodes = self.nodes.values_mut().filter_map(|n| n.theme.as_mut());
            for theme in nodes.chain([&mut self.theme]) {
                Rc::make_mut(theme).resolve(dark);
            }
            self.skip_transitions();
            self.request_layout();
        }
    }

    /// Starts looking for the fonts installed on this computer, on another thread.
    ///
    /// This happens by itself when some text needs one, such as Japanese, and can take seconds the
    /// first time. Until then its letters stay blank. Call this early if such text is likely.
    pub fn load_system_fonts(&mut self) {
        self.text.want(Wanted::Soon);
    }

    pub(crate) fn fonts_found(&mut self, found: Found) {
        self.text.found(found);
        self.request_layout();
    }

    /// Adds a font from TTF or OTF data.
    pub fn add_font(&mut self, data: Vec<u8>) {
        self.text.add_font(data);
        self.request_layout();
    }

    // ---- Signals, timers and application state ----

    /// Calls `f` whenever `from` sends `signal`.
    pub fn connect<W: Widget, A: Clone + 'static>(
        &mut self,
        from: Handle<W>,
        signal: Signal<W, A>,
        mut f: impl FnMut(&mut Ui, A) + 'static,
    ) -> Connection {
        let handler: Handler = Box::new(move |ui, args| {
            let args = args.downcast_ref::<A>().expect("two signals of this widget share a name");
            f(ui, args.clone());
        });
        let c = self.handlers.insert(Some(handler));
        self.listeners.entry((from.id, signal.name)).or_default().push(c);
        c
    }

    pub fn disconnect(&mut self, connection: Connection) {
        self.handlers.remove(connection);
        self.listeners.values_mut().for_each(|l| l.retain(|c| *c != connection));
    }

    /// Calls `f` with `true` when the pointer gets over a node or anything inside it, and with
    /// `false` when it leaves. [`Ui::is_pointer_over`] says what counts.
    pub fn on_pointer_over(
        &mut self,
        node: impl Into<NodeId>,
        mut f: impl FnMut(&mut Ui, bool) + 'static,
    ) -> Connection {
        let id = node.into();
        let c = self.handlers.insert(Some(Box::new(move |ui, over| {
            f(ui, *over.downcast_ref().expect("only sent with a bool"));
        })));
        self.listeners.entry((id, POINTER_OVER)).or_default().push(c);
        self.watched.entry(id).or_default();
        self.update_pointer_over();
        c
    }

    /// Sends a signal on behalf of a widget. Handlers run once the current event is finished.
    pub fn emit<W: Widget, A: Clone + 'static>(&mut self, from: Handle<W>, signal: Signal<W, A>, args: A) {
        self.emit_from(from.id, signal.name, args);
    }

    pub(crate) fn emit_from(&mut self, from: NodeId, name: &'static str, args: impl Any) {
        self.queue.push_back(Queued::Signal { from, name, args: Box::new(args) });
    }

    /// Runs `f` once, after a delay.
    pub fn after(&mut self, delay: Duration, f: impl FnOnce(&mut Ui) + 'static) -> TimerId {
        let mut f = Some(f);
        let run = Box::new(move |ui: &mut Ui| {
            if let Some(f) = f.take() {
                f(ui);
            }
            false
        });
        self.timers.insert(Timer { due: self.now + delay, every: None, run: Some(run) })
    }

    /// Runs `f` again and again until it returns `false` or the timer is cancelled.
    pub fn every(&mut self, interval: Duration, f: impl FnMut(&mut Ui) -> bool + 'static) -> TimerId {
        let interval = interval.max(Duration::from_millis(1));
        self.timers.insert(Timer { due: self.now + interval, every: Some(interval), run: Some(Box::new(f)) })
    }

    pub fn cancel(&mut self, timer: TimerId) {
        self.timers.remove(timer);
    }

    /// A handle for other threads, which lets them run closures on this one and wakes the window up.
    /// The closures run in [`Ui::tick`].
    pub fn remote(&self) -> Remote {
        self.inbox.remote()
    }

    /// Calls `f`, from whichever thread it happens on, when a [`Remote`] has queued something and
    /// [`Ui::tick`] is needed. [`App`](crate::App) takes care of this; it is for embedding the
    /// library in another event loop.
    pub fn on_wake(&mut self, f: impl Fn() + Send + Sync + 'static) {
        self.inbox.on_wake(Arc::new(f));
        self.text.work_in_background(self.inbox.remote());
        self.images.work_in_background(self.inbox.remote());
    }

    /// Stores application data, one value per type. Handlers reach it with [`Ui::state`] and [`Ui::with_state`].
    pub fn insert_state<S: 'static>(&mut self, state: S) {
        self.state.insert(TypeId::of::<S>(), Box::new(state));
    }

    /// Reads application data. Panics if none of this type was stored.
    pub fn state<S: 'static>(&self) -> &S {
        self.state.get(&TypeId::of::<S>()).and_then(|s| s.downcast_ref()).unwrap_or_else(|| missing_state::<S>())
    }

    /// Changes application data without touching the interface. See [`Ui::with_state`] to do both.
    pub fn state_mut<S: 'static>(&mut self) -> &mut S {
        self.state.get_mut(&TypeId::of::<S>()).and_then(|s| s.downcast_mut()).unwrap_or_else(|| missing_state::<S>())
    }

    /// Hands out the interface and the application data at the same time.
    pub fn with_state<S: 'static, R>(&mut self, f: impl FnOnce(&mut Ui, &mut S) -> R) -> R {
        let mut boxed = self.state.remove(&TypeId::of::<S>()).unwrap_or_else(|| missing_state::<S>());
        let r = f(self, boxed.downcast_mut().expect("stored under its own type"));
        self.state.entry(TypeId::of::<S>()).or_insert(boxed);
        r
    }

    /// Runs queued signals until none are left.
    fn flush(&mut self) {
        if self.flushing {
            return;
        }
        self.flushing = true;
        let mut steps = 0;
        while let Some(q) = self.queue.pop_front() {
            steps += 1;
            assert!(steps < 100_000, "signals keep triggering each other");
            match q {
                Queued::Event(id, e) => {
                    self.deliver(id, &e);
                }
                Queued::ClosePopup(id) => self.close_popup(id),
                Queued::Call(f) => f(self),
                Queued::Shortcut(id) => {
                    // Taken out while it runs, so it may remove itself.
                    if let Some(mut f) = self.shortcut_handlers.get_mut(id).and_then(Option::take) {
                        f(self);
                        if let Some(slot) = self.shortcut_handlers.get_mut(id) {
                            *slot = Some(f);
                        }
                    }
                }
                Queued::Signal { from, name, args } => {
                    for c in self.listeners.get(&(from, name)).cloned().unwrap_or_default() {
                        // Taken out while it runs, so it may change connections itself.
                        if let Some(mut f) = self.handlers.get_mut(c).and_then(Option::take) {
                            f(self, &*args);
                            if let Some(slot) = self.handlers.get_mut(c) {
                                *slot = Some(f);
                            }
                        }
                    }
                }
            }
        }
        self.flushing = false;
    }

    // ---- Shortcuts ----

    /// Runs `f` when a key is pressed, whatever has focus. The focused widget gets the key first, and
    /// among shortcuts for the same key the newest one wins.
    ///
    /// While the user types in a text field, only media keys, Escape, F keys and keys pressed with
    /// Ctrl or Alt count. While a menu or a dialog is open, only media keys do. Space runs its shortcut instead
    /// of a button that was clicked with the mouse, but still presses one reached with Tab.
    ///
    /// ```
    /// # use pleach::prelude::*;
    /// # fn build(ui: &mut Ui, search: Handle<LineEdit>) {
    /// ui.shortcut(Key::Space, |_| println!("play or pause"));
    /// ui.shortcut(Mods::CTRL + Key::Char('f'), move |ui| ui.focus(search));
    /// # }
    /// ```
    pub fn shortcut(&mut self, keys: impl Into<Shortcut>, f: impl FnMut(&mut Ui) + 'static) -> ShortcutId {
        let id = self.shortcut_handlers.insert(Some(Box::new(f)));
        self.shortcuts.push((id, keys.into()));
        id
    }

    pub fn remove_shortcut(&mut self, id: ShortcutId) {
        self.shortcut_handlers.remove(id);
        self.shortcuts.retain(|(s, _)| *s != id);
    }

    // ---- Window ----

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = Some(title.into());
    }

    /// Closes the window after the current event. The [`Ui::before_close`] hook still runs, but
    /// cannot stop it.
    pub fn quit(&mut self) {
        self.quit = true;
    }

    /// Whether the window is minimised. Nothing is drawn then, so tweens jump to their end and
    /// [`Ui::on_frame`] pauses. Timers go on.
    ///
    /// Not known on Wayland, where this stays `false`.
    pub fn is_minimized(&self) -> bool {
        self.minimized
    }

    /// Runs `f` when the window has been minimised (`true`) or is back (`false`), for example to
    /// stop work that nobody can see. Replaces an earlier handler.
    pub fn on_minimized(&mut self, f: impl FnMut(&mut Ui, bool) + 'static) {
        self.on_minimized = Some(Box::new(f));
    }

    fn minimize(&mut self, minimized: bool) {
        if std::mem::replace(&mut self.minimized, minimized) == minimized {
            return;
        }
        self.on_frame.iter_mut().for_each(|f| f.last = None);
        self.lively = None;
        self.finish_all();
        if let Some(mut f) = self.on_minimized.take() {
            f(self, minimized);
            self.on_minimized.get_or_insert(f);
        }
    }

    /// Runs `f` when the window gets the focus (`true`) or loses it to another window (`false`), for
    /// example to pause effects while the user is elsewhere. Replaces an earlier handler.
    ///
    /// It also tells how things stand once the window opens, which on X11 can be `false` for a moment.
    /// Whatever the mouse was holding has been let go before it hears of a loss.
    pub fn on_focus(&mut self, f: impl FnMut(&mut Ui, bool) + 'static) {
        self.on_focus = Some(Box::new(f));
    }

    fn change_focus(&mut self, focus: bool) {
        if self.window_focus.replace(focus) == Some(focus) {
            return;
        }
        if let Some(mut f) = self.on_focus.take() {
            f(self, focus);
            self.on_focus.get_or_insert(f);
        }
    }

    /// Runs `f` when files from another program are dragged over the window, dragged away again or
    /// dropped. Replaces an earlier handler.
    ///
    /// ```
    /// # use pleach::prelude::*;
    /// # fn build(ui: &mut Ui, hint: Handle<Label>) {
    /// ui.on_file_drop(move |ui, drop| match drop {
    ///     FileDrop::Hovered(files) => ui[hint].set_text(format!("Let go to add {}", files.len())),
    ///     FileDrop::Left => ui[hint].set_text(""),
    ///     FileDrop::Dropped(files) => {
    ///         ui[hint].set_text("");
    ///         ui.raise(); // The other program still has the keyboard.
    ///         files.iter().for_each(|file| println!("{}", file.display()));
    ///     }
    /// });
    /// # }
    /// ```
    ///
    /// - After `Hovered` comes either `Left` or `Dropped`, not both. `Hovered` can come again with
    ///   more files.
    /// - The window does not need focus, and an open dialog or menu does not stop it. Check for one
    ///   yourself if files should wait until it is closed.
    /// - Folders arrive as one path. Paths need not be valid UTF-8 on every platform.
    /// - A [`VirtualList`](crate::widgets::VirtualList) with
    ///   [`accepts_files`](crate::widgets::VirtualList::accepts_files) can take what is dropped onto
    ///   its rows. Then this gets `Left`, as nothing is left to do here.
    ///
    /// Works on X11, Windows and macOS, but not on Wayland, where nothing arrives. On X11 links are
    /// followed, so the path is that of the real file, and one file that cannot be found or whose
    /// name is not valid UTF-8 makes the whole drag go unnoticed.
    pub fn on_file_drop(&mut self, f: impl FnMut(&mut Ui, &FileDrop) + 'static) {
        self.on_file_drop = Some(Box::new(f));
    }

    fn file_drop(&mut self, mut drop: &FileDrop) {
        match drop {
            FileDrop::Hovered(files) => self.hold_files(files),
            FileDrop::Left => {
                self.end_files(None);
                self.pointer = None;
            }
            FileDrop::Dropped(files) => {
                if self.end_files(Some(files)) {
                    drop = &FileDrop::Left;
                }
            }
        }
        self.update_hover();
        if let Some(mut f) = self.on_file_drop.take() {
            f(self, drop);
            // Unless it has put another one in its place.
            self.on_file_drop.get_or_insert(f);
        }
    }

    /// Brings the window to the front and gives it focus, also when it is minimised. Some desktops
    /// only let it ask for attention.
    pub fn raise(&mut self) {
        self.raise = true;
    }

    /// Runs `f` when the window is about to close, for example to save settings. Return `false` to
    /// keep it open when the user closes it. Replaces an earlier hook.
    ///
    /// It does not run when the process is killed.
    pub fn before_close(&mut self, f: impl FnMut(&mut Ui) -> bool + 'static) {
        self.before_close = Some(Box::new(f));
    }

    /// Runs the [`Ui::before_close`] hook and returns whether the window should close. This is what
    /// the window's close button does; call it yourself in tests or your own event loop.
    pub fn request_close(&mut self) -> bool {
        let Some(mut f) = self.before_close.take() else { return true };
        let close = f(self) || self.quit;
        if !close {
            // Unless it has put another one in its place.
            self.before_close.get_or_insert(f);
        }
        self.flush();
        close
    }

    /// Lets the window cover the whole screen it is on, or puts it back.
    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }

    /// Whether the window covers the whole screen. On X11 this is what was last asked for, since the
    /// desktop does not report changes it makes on its own.
    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// Hides the pointer until it moves or a button is pressed. See [`Ui::hide_pointer_after`] to
    /// hide it again after that.
    pub fn hide_pointer(&mut self) {
        self.hide_tooltip();
        self.pointer_hidden = true;
        self.update_pointer_over();
    }

    /// Hides the pointer whenever it has not been used for this long, as video players do. `None`
    /// stops that. It never hides while a button is held.
    pub fn hide_pointer_after(&mut self, rest: impl Into<Option<Duration>>) {
        self.pointer_rest = rest.into();
        self.pointer_used = self.now;
    }

    /// When a resting pointer should hide, if it should at all.
    fn pointer_hides_at(&self) -> Option<Instant> {
        let waits = self.pointer.is_some() && self.captured.is_none() && !self.pointer_hidden;
        self.pointer_rest.filter(|_| waits).map(|rest| self.pointer_used + rest)
    }

    fn pointer_was_used(&mut self) {
        self.pointer_used = self.now;
        if std::mem::take(&mut self.pointer_hidden) {
            self.update_pointer_over();
        }
    }

    pub fn is_pointer_hidden(&self) -> bool {
        self.pointer_hidden
    }

    pub fn clipboard(&mut self) -> &mut dyn Clipboard {
        &mut *self.clipboard
    }

    /// Replaces the clipboard, for embedding or tests.
    pub fn set_clipboard(&mut self, clipboard: impl Clipboard + 'static) {
        self.clipboard = Box::new(clipboard);
    }

    /// The modifier keys held right now.
    pub fn mods(&self) -> Mods {
        self.mods
    }

    /// Size of the window in logical pixels. Zooming in makes it smaller, since each pixel gets bigger.
    pub fn size(&self) -> Vec2 {
        self.size
    }

    /// How many physical pixels a logical pixel covers, zoom included.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Sets the window size in logical pixels, and how many physical pixels each one covers, both
    /// as they are without zoom.
    pub fn resize(&mut self, size: Vec2, scale: f32) {
        self.window = (size, scale);
        let (size, scale) = (size * (1.0 / self.zoom), scale * self.zoom);
        if (self.size, self.scale) != (size, scale) {
            (self.size, self.scale) = (size, scale);
            self.close_popups();
            self.request_layout();
        }
    }

    /// How much the interface is enlarged. 1.0 is the normal size.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Enlarges or shrinks the whole interface, from 0.5 to 3.0. Users can do the same with
    /// Ctrl+Plus and Ctrl+Minus, and go back to 1.0 with Ctrl+0.
    pub fn set_zoom(&mut self, zoom: f32) {
        let (smallest, largest) = (ZOOM_STEPS[0], ZOOM_STEPS[ZOOM_STEPS.len() - 1]);
        let old = std::mem::replace(&mut self.zoom, zoom.clamp(smallest, largest));
        if old != self.zoom {
            // The pointer stays where it is on the screen, so its place in the interface changes.
            self.pointer = self.pointer.map(|p| p * (old / self.zoom));
            self.last_press = None;
            self.resize(self.window.0, self.window.1);
        }
    }

    fn step_zoom(&mut self, larger: bool) {
        let old = self.zoom;
        let next = if larger {
            ZOOM_STEPS.into_iter().find(|z| *z > old + 0.01)
        } else {
            ZOOM_STEPS.into_iter().rev().find(|z| *z < old - 0.01)
        };
        self.set_zoom(next.unwrap_or(old));
        if larger && let Some(screen) = self.screen {
            let needs = self.min_size() * self.scale;
            if needs.x > screen.x || needs.y > screen.y {
                self.set_zoom(old);
            }
        }
    }

    /// The smallest window that fits the content.
    pub fn min_size(&mut self) -> Vec2 {
        self.layout();
        self.measure(self.root)
    }

    // ---- Layout ----

    pub(crate) fn request_layout(&mut self) {
        (self.needs_layout, self.needs_redraw) = (true, true);
    }

    pub(crate) fn request_redraw(&mut self) {
        self.needs_redraw = true;
    }

    /// Brings every rectangle up to date. Does nothing if nothing changed.
    pub fn layout(&mut self) {
        // Building the rows of a list may ask for a layout, which is the one going on.
        if !self.needs_layout || std::mem::replace(&mut self.laying_out, true) {
            return;
        }
        // Heights that depend on widths settle in two rounds; the rest is a safety margin.
        for _ in 0..4 {
            self.pass += 1;
            self.nodes.values_mut().for_each(|n| n.min = None);
            let size = self.size.max(self.measure(self.root));
            self.place(self.root, Rect::at(Vec2::ZERO, size));
            for i in 0..self.popups.len() {
                self.place_popup(i);
            }
            self.update_lists();
            let pass = self.pass;
            let settled = |n: &Node| n.placed != pass || n.assumed_width.is_none_or(|w| (w - n.rect.w).abs() < 0.5);
            if self.nodes.values().all(settled) {
                break;
            }
        }
        (self.needs_layout, self.laying_out) = (false, false);
        if let Some(f) = self.focused
            && !self.is_shown(f)
        {
            self.focused = None;
        }
        if self.popups.iter().any(|p| p.is_attached() && !self.is_shown(p.owner)) {
            self.close_attached(|ui, p| !ui.is_shown(p.owner));
        }
        self.enter_dialog();
        self.update_hover();
    }

    fn place_popup(&mut self, i: usize) {
        let (id, owner) = (self.popups[i].root, self.popups[i].owner);
        let (min, win) = (self.measure(id), self.size);
        let anchor = match self.popups[i].kind {
            PopupKind::Menu(rect) => rect,
            PopupKind::Attached => self.rect(owner),
            PopupKind::Dialog { .. } => return self.place(id, Rect::at(Vec2::ZERO, win).centered(min.min(win))),
        };
        let anchor = self.placement(owner).rect(anchor);
        let size = vec2(min.x.max(anchor.w).min(win.x), min.y.min(win.y - 8.0));
        let (below, above) = (anchor.bottom() + 3.0, anchor.y - 3.0 - size.y);
        let y = if below + size.y <= win.y || above < 0.0 { below.min(win.y - size.y - 4.0).max(0.0) } else { above };
        let x = anchor.x.min(win.x - size.x).max(0.0);
        self.place(id, Rect::at(vec2(x, y), size));
    }

    pub(crate) fn measure(&mut self, id: NodeId) -> Vec2 {
        if let Some(m) = self.node(id).min {
            return m;
        }
        self.node_mut(id).assumed_width = None;
        let m = self.run(id, |w, cx| w.min_size(cx)).unwrap_or_default();
        let n = self.node_mut(id);
        let m = m.max(n.props.min_size);
        n.min = Some(m);
        m
    }

    pub(crate) fn place(&mut self, id: NodeId, rect: Rect) {
        let (pass, scale) = (self.pass, self.scale);
        let n = self.node_mut(id);
        (n.rect, n.placed) = (rect.snapped(scale), pass);
        self.run(id, |w, cx| w.arrange(cx));
    }

    pub(crate) fn expected_width(&mut self, id: NodeId, first_guess: f32) -> f32 {
        let n = self.node_mut(id);
        let w = if n.placed > 0 { n.rect.w } else { first_guess };
        n.assumed_width = Some(w);
        w
    }

    /// Takes the widget out of its node, runs `f`, and puts it back.
    fn run<R>(&mut self, id: NodeId, f: impl FnOnce(&mut dyn Widget, &mut Cx) -> R) -> Option<R> {
        let mut w = self.nodes.get_mut(id)?.widget.take()?;
        let r = f(&mut *w, &mut Cx { ui: self, id });
        if let Some(n) = self.nodes.get_mut(id) {
            n.focusable = w.focusable();
            n.widget = Some(w);
        }
        Some(r)
    }

    // ---- Input ----

    /// Feeds one input event through the tree and runs the signals it causes.
    pub fn input(&mut self, input: Input) {
        self.layout();
        match input {
            Input::PointerMoved(p) => {
                if self.pointer.replace(p) != Some(p) {
                    self.pointer_was_used();
                }
                self.start_node_drag(p);
                self.update_hover();
                if self.is_dragging_node() || self.is_dragging_files() {
                    self.move_drag();
                } else if let Some(id) = self.captured.map(|c| c.0).or(self.hovered) {
                    self.deliver(id, &Event::Move { pos: p });
                }
            }
            Input::PointerLeft => {
                self.pointer = None;
                self.update_hover();
            }
            Input::Pressed(b) => self.press(b),
            Input::Released(button) => {
                self.pointer_was_used();
                self.held = None;
                if self.is_dragging_node() && button == MouseButton::Left {
                    self.drop_dragged();
                    self.update_hover();
                }
                if let Some((id, b)) = self.captured
                    && b == button
                {
                    self.captured = None;
                    self.build_waiting_rows();
                    let pos = self.pointer.unwrap_or(vec2(-1.0, -1.0));
                    let inside = self.contains(id) && self.hit(pos).is_some_and(|h| self.ancestors(h).any(|a| a == id));
                    self.deliver(id, &Event::Release { pos, button, inside });
                    self.update_hover();
                }
            }
            Input::Scrolled(delta) => {
                if let Some(target) = self.pointer.and_then(|p| self.hit(p)) {
                    self.bubble(target, &Event::Wheel { delta, mods: self.mods });
                }
            }
            Input::Minimized(m) => self.minimize(m),
            Input::FileDrop(d) => self.file_drop(&d),
            Input::FilesAt(p) => {
                self.files_placed = true;
                if self.pointer.replace(p) != Some(p) {
                    self.move_drag();
                }
            }
            Input::FocusLost => {
                self.cancel_drag();
                self.let_go();
                self.change_focus(false);
            }
            Input::FocusGained => self.change_focus(true),
            Input::Mods(m) => self.mods = m,
            Input::Key(k) => self.key(k),
            Input::Text(t) => {
                if let Some(f) = self.focused {
                    self.blink_start = self.now;
                    self.deliver(f, &Event::Text(t));
                }
            }
        }
        self.flush();
    }

    /// Ends what the mouse is holding, without a click.
    fn let_go(&mut self) {
        if let Some((id, button)) = self.captured.take() {
            self.build_waiting_rows();
            self.deliver(id, &Event::Release { pos: self.pointer.unwrap_or_default(), button, inside: false });
            self.update_hover();
        }
    }

    fn press(&mut self, button: MouseButton) {
        self.pointer_was_used();
        let Some(pos) = self.pointer else { return };
        self.hide_tooltip();
        if !self.close_popups_around(pos) {
            return;
        }
        let clicks = match self.last_press {
            Some((at, p, b, n))
                if b == button
                    && self.now - at < DOUBLE_CLICK
                    && (p.x - pos.x).abs().max((p.y - pos.y).abs()) < 5.0 =>
            {
                n + 1
            }
            _ => 1,
        };
        self.last_press = Some((self.now, pos, button, clicks));
        let Some(target) = self.hit(pos) else { return };
        if !self.is_enabled(target) {
            return;
        }
        let blocking = self.blocking();
        let user = self.bubble(target, &Event::Press { pos, button, clicks, mods: self.mods });
        if button == MouseButton::Left {
            self.prepare_drag(pos, user);
        }
        if let Some(id) = user {
            self.captured = Some((id, button));
            // A press that opened a popup has already moved focus there.
            if self.focusable(id) && self.blocking() == blocking && !self.in_attached(id) {
                self.focus_with(id, false);
            }
        }
    }

    fn key(&mut self, k: KeyPress) {
        self.hide_tooltip();
        self.blink_start = self.now;
        self.request_redraw();
        let (key, mods) = (k.key, k.mods);
        if key == Key::Escape && self.is_dragging() && !self.is_dragging_files() {
            return self.cancel_drag();
        }
        if let Some(p) = self.popups.last().filter(|p| p.is_attached())
            && LIST_KEYS.contains(&key)
            && !mods.ctrl
            && !mods.alt
        {
            let root = p.root;
            if self.deliver(root, &Event::Key(k.clone())) {
                return;
            }
            if key == Key::Escape {
                return self.close_popup(root);
            }
        }
        let shortcut = self.shortcut_for(&k);
        // A button that was clicked with the mouse does not hold on to Space.
        let repeat = k.repeat;
        if key == Key::Space && !self.focus_by_keyboard && self.run_shortcut(shortcut, repeat) {
            return;
        }
        if let Some(f) = self.focused
            && self.is_enabled(f)
            && self.bubble(f, &Event::Key(k)).is_some()
        {
            return;
        }
        if self.run_shortcut(shortcut, repeat) {
            return;
        }
        match key {
            Key::Tab if !mods.ctrl && !mods.alt => self.focus_next(mods.shift),
            Key::Escape => {
                if let Some(p) = self.popups.last() {
                    self.close_popup(p.root);
                }
            }
            // On many keyboards plus is Shift and the key for equals.
            Key::Char('+' | '=') if mods.ctrl && !mods.alt => self.step_zoom(true),
            Key::Char('-' | '_') if mods.ctrl && !mods.alt => self.step_zoom(false),
            Key::Char('0') if mods.ctrl && !mods.alt => self.set_zoom(1.0),
            _ => {}
        }
    }

    /// The shortcut a key press stands for, if it may run now.
    fn shortcut_for(&mut self, k: &KeyPress) -> Option<(ShortcutId, Shortcut)> {
        let found = *self.shortcuts.iter().rev().find(|(_, s)| s.matches(k))?;
        let typing = !(k.mods.ctrl || k.mods.alt || matches!(k.key, Key::F(_) | Key::Escape));
        let allowed = k.key.is_media() || (self.blocking() == 0 && !(typing && self.is_typing()));
        allowed.then_some(found)
    }

    /// Whether the focused widget takes text.
    fn is_typing(&mut self) -> bool {
        self.focused.is_some_and(|f| self.run(f, |w, cx| w.text_caret(cx)).flatten().is_some())
    }

    /// Returns whether there was one, even if it does not run because the key is only held.
    fn run_shortcut(&mut self, shortcut: Option<(ShortcutId, Shortcut)>, repeat: bool) -> bool {
        let Some((id, s)) = shortcut else { return false };
        if s.repeats || !repeat {
            self.queue.push_back(Queued::Shortcut(id));
        }
        true
    }

    /// Sends an event to a node and then its ancestors until one uses it. Returns that node.
    fn bubble(&mut self, from: NodeId, event: &Event) -> Option<NodeId> {
        let mut next = Some(from);
        while let Some(id) = next {
            next = self.nodes.get(id)?.parent;
            if self.is_enabled(id) && self.deliver(id, event) {
                return Some(id);
            }
        }
        None
    }

    fn deliver(&mut self, id: NodeId, event: &Event) -> bool {
        let at = self.placement(id);
        let mut event = event.clone();
        if at != Placement::NONE {
            event.pos_mut().into_iter().for_each(|p| *p = at.undo(*p));
        }
        self.run(id, |w, cx| w.event(cx, &event)).unwrap_or(false)
    }

    /// The front-most node under a point. Open popups hide everything behind them, unless they are
    /// attached to something.
    fn hit(&self, p: Vec2) -> Option<NodeId> {
        self.hit_solid(p, &|_| false)
    }

    fn hit_solid(&self, p: Vec2, solid: &dyn Fn(NodeId) -> bool) -> Option<NodeId> {
        for popup in self.popups.iter().rev() {
            let hit = self.hit_in(popup.root, p, solid);
            if !popup.is_attached() || hit.is_some() {
                return hit;
            }
            if self.covers(popup.root, p) {
                return Some(popup.root);
            }
        }
        self.hit_in(self.root, p, solid)
    }

    /// The front-most node under a point inside `id`. Nodes that let the pointer through only count
    /// if `solid` says so.
    fn hit_in(&self, id: NodeId, p: Vec2, solid: &dyn Fn(NodeId) -> bool) -> Option<NodeId> {
        let n = self.nodes.get(id)?;
        let w = n.widget.as_deref()?;
        let look = self.look(id);
        if !look.is_visible() {
            return None;
        }
        let p = look.placement(n.rect).undo(p);
        let inside = n.rect.contains(p);
        if n.placed != self.pass || (w.clips() && !inside) {
            return None;
        }
        let child = n.children.iter().rev().find_map(|c| self.hit_in(*c, p, solid));
        child.or_else(|| (inside && (w.catches_mouse() || solid(id))).then_some(id))
    }

    /// Like [`Ui::ancestors`], but goes on from a popup to the node that opened it.
    fn origins(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        let owner = |n: NodeId| self.popups.iter().find(|p| p.root == n).map(|p| p.owner);
        std::iter::successors(Some(id), move |n| self.nodes.get(*n)?.parent.or_else(|| owner(*n)))
    }

    /// What the pointer is over or holds, and everything around that.
    fn under_pointer(&self, solid: &dyn Fn(NodeId) -> bool) -> Vec<NodeId> {
        let Some(p) = self.pointer.filter(|_| !self.pointer_hidden) else { return Vec::new() };
        let hit = || {
            for popup in self.popups.iter().rev() {
                let hit = self.hit_in(popup.root, p, solid);
                if popup.is_dialog() || hit.is_some() {
                    return hit;
                }
            }
            self.hit_in(self.root, p, solid)
        };
        let front = self.captured.map(|c| c.0).or_else(hit);
        front.map_or(Vec::new(), |n| self.origins(n).collect())
    }

    /// Whether the pointer is over a node or anything inside it, and nothing else covers that spot.
    ///
    /// A menu belongs to the node that opened it, and while a button is held the pointer stays with
    /// the node it was pressed on. A hidden pointer is over nothing.
    pub fn is_pointer_over(&self, node: impl Into<NodeId>) -> bool {
        let id = node.into();
        self.under_pointer(&|n| n == id || self.watched.contains_key(&n)).contains(&id)
    }

    /// Tells the handlers of [`Ui::on_pointer_over`] what changed.
    fn update_pointer_over(&mut self) {
        if self.watched.is_empty() {
            return;
        }
        let under = self.under_pointer(&|n| self.watched.contains_key(&n));
        let mut changed = Vec::new();
        for (id, was) in &mut self.watched {
            let over = under.contains(id);
            if std::mem::replace(was, over) != over {
                changed.push((over, *id));
            }
        }
        // What it left comes first.
        changed.sort();
        changed.into_iter().for_each(|(over, id)| self.emit_from(id, POINTER_OVER, over));
    }

    fn update_hover(&mut self) {
        // While something is dragged that did not start in a list, only lists that want it react.
        let free = !self.is_dragging_node() && !self.is_dragging_files();
        let under = self.pointer.filter(|_| free).and_then(|p| self.hit(p));
        let new = match self.captured {
            Some((c, _)) => under.filter(|u| self.ancestors(*u).any(|a| a == c)).map(|_| c),
            None => under,
        };
        if new != self.hovered {
            let old = std::mem::replace(&mut self.hovered, new);
            self.hide_tooltip();
            self.hover_since = self.now;
            for (id, e) in [(old, Event::Leave), (new, Event::Enter)] {
                if let Some(id) = id {
                    self.queue.push_back(Queued::Event(id, e));
                }
            }
            self.request_redraw();
        }
        self.update_pointer_over();
    }

    /// The pointer shape for whatever is under it.
    pub fn cursor(&mut self) -> Cursor {
        let Some(id) = self.captured.map(|c| c.0).or(self.hovered) else { return Cursor::Arrow };
        let pos = self.pointer.unwrap_or_default();
        if !self.is_enabled(id) {
            return Cursor::Arrow;
        }
        let pos = self.placement(id).undo(pos);
        self.run(id, |w, cx| w.cursor(cx, pos)).unwrap_or_default()
    }

    // ---- Focus ----

    fn focusable(&self, id: NodeId) -> bool {
        self.is_enabled(id) && self.node(id).focusable
    }

    /// Whether the keyboard, rather than the pointer, moved focus last.
    pub fn keyboard_focus(&self) -> bool {
        self.focus_by_keyboard
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    /// Moves keyboard focus to a node. While a dialog is open, a node behind it has to wait until
    /// the dialog closes.
    pub fn focus(&mut self, node: impl Into<NodeId>) {
        self.focus_with(node.into(), self.focus_by_keyboard);
    }

    fn focus_with(&mut self, id: NodeId, by_keyboard: bool) {
        if let Some(i) = self.popups.iter().rposition(Popup::is_dialog)
            && self.layer(id) < i + 1
        {
            self.popups[i].restore_focus = Some(id);
            return;
        }
        self.focus_by_keyboard = by_keyboard;
        self.blink_start = self.now;
        self.request_redraw();
        if self.focused != Some(id) {
            self.enter_row(id);
            if let Some(old) = self.focused.replace(id) {
                self.queue.push_back(Queued::Event(old, Event::Blur));
            }
            self.queue.push_back(Queued::Event(id, Event::Focus { by_keyboard }));
            self.close_unfocused();
        }
    }

    /// Takes keyboard focus away from whatever has it.
    pub fn blur(&mut self) {
        if let Some(old) = self.focused.take() {
            self.queue.push_back(Queued::Event(old, Event::Blur));
            self.request_redraw();
            self.close_unfocused();
        }
    }

    /// Moves focus to the next widget that takes it, or the previous one.
    pub fn focus_next(&mut self, backwards: bool) {
        self.layout();
        let mut stops = Vec::new();
        let menu = self.popups.iter().rev().find(|p| !p.is_attached());
        self.collect_stops(menu.map_or(self.root, |p| p.root), &mut stops);
        if stops.is_empty() {
            return;
        }
        let n = stops.len();
        let at = self.focused.and_then(|f| stops.iter().position(|s| *s == f));
        let to = match (at, backwards) {
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
            (None, false) => 0,
            (None, true) => n - 1,
        };
        self.focus_with(stops[to], true);
        self.reveal(stops[to]);
    }

    fn collect_stops(&self, id: NodeId, out: &mut Vec<NodeId>) {
        if self.is_shown(id) && !self.node(id).props.disabled {
            if self.focusable(id) {
                out.push(id);
            }
            match self.node(id).get::<VirtualList>() {
                // Only the current row, or Tab would take forever to get out.
                Some(list) => list.current_node().into_iter().for_each(|row| self.collect_stops(row, out)),
                None => self.children(id).iter().for_each(|c| self.collect_stops(*c, out)),
            }
        }
    }

    /// Scrolls whatever is needed to bring a node into view.
    pub fn reveal(&mut self, node: impl Into<NodeId>) {
        self.layout();
        let id = node.into();
        let rect = self.rect(id);
        for a in self.ancestors(id).skip(1).collect::<Vec<_>>() {
            self.deliver(a, &Event::Reveal(rect));
        }
    }

    /// Where typed text goes, if the focused widget accepts any.
    pub(crate) fn text_caret(&mut self) -> Option<Rect> {
        let f = self.focused?;
        let caret = self.run(f, |w, cx| w.text_caret(cx)).flatten()?;
        Some(self.placement(f).rect(caret))
    }

    // ---- Popups and tooltips ----

    /// Opens `node` next to `anchor`, above everything else, and focuses it. Escape or a click
    /// outside closes it, as does removing `owner`.
    pub fn open_popup<N: IntoNode>(&mut self, owner: impl Into<NodeId>, anchor: Rect, node: N) -> N::Handle {
        let owner = owner.into();
        let goes_back = self.focusable(owner) && !self.in_attached(owner);
        let restore_focus = if goes_back { Some(owner) } else { self.focused };
        let root = self.push_popup(owner, PopupKind::Menu(anchor), restore_focus, node.into_scene());
        self.focus_with(root, self.focus_by_keyboard);
        N::handle(root)
    }

    /// Opens `node` right under `owner`, such as suggestions under a text field. Focus stays where
    /// it is, so typing goes on, and the rest of the window can still be used.
    ///
    /// Up, Down, Page Up, Page Down, Enter and Escape go to `node` first, and on to the focused
    /// widget if it does not use them. Escape closes the popup if nobody wants it. So does a click
    /// elsewhere, focus moving away, and attaching something else to the same owner.
    pub fn attach_popup<N: IntoNode>(&mut self, owner: impl Into<NodeId>, node: N) -> N::Handle {
        let owner = owner.into();
        self.close_attached(|_, p| p.owner == owner);
        N::handle(self.push_popup(owner, PopupKind::Attached, None, node.into_scene()))
    }

    /// Opens `node` in the middle of the window, such as a question that needs an answer. It is as
    /// large as its content needs.
    ///
    /// Everything behind it is dimmed and gets no mouse or keys until the dialog closes, and of the
    /// [shortcuts](Ui::shortcut) only media keys run. Menus that are open close first. The first
    /// widget inside gets focus, unless you focus another one, and Tab stays inside.
    ///
    /// Close it with [`Ui::close_dialog`]. Escape closes it too, but a click beside it does not.
    /// Focus then goes back to where it was.
    ///
    /// ```
    /// # use pleach::prelude::*;
    /// # fn build(ui: &mut Ui) {
    /// let dialog = ui.open_dialog(scene! {
    ///     PanelContainer {
    ///         VBoxContainer {
    ///             Label { text: "Delete this playlist?" }
    ///             Button { name: "Delete", text: "Delete" }
    ///         }
    ///     }
    /// });
    /// let delete: Handle<Button> = ui.get(dialog, "Delete");
    /// ui.connect(delete, Button::PRESSED, move |ui, _| ui.close_dialog(dialog));
    /// # }
    /// ```
    pub fn open_dialog<N: IntoNode>(&mut self, node: N) -> N::Handle {
        self.close_popups();
        self.hide_tooltip();
        let back = self.focused;
        let root = self.push_popup(self.root, PopupKind::Dialog { enter: true }, back, node.into_scene());
        self.focus_with(root, self.focus_by_keyboard);
        N::handle(root)
    }

    pub fn close_dialog(&mut self, dialog: impl Into<NodeId>) {
        self.close_popup(dialog);
    }

    pub fn has_dialog(&self) -> bool {
        self.popups.iter().any(Popup::is_dialog)
    }

    /// Gives focus to the first widget of a dialog that has just opened.
    fn enter_dialog(&mut self) {
        let Some(p) = self.popups.iter_mut().rev().find(|p| p.is_dialog()) else { return };
        if std::mem::replace(&mut p.kind, PopupKind::Dialog { enter: false }) != (PopupKind::Dialog { enter: true }) {
            return;
        }
        let root = p.root;
        let mut stops = Vec::new();
        self.collect_stops(root, &mut stops);
        if let Some(first) = stops.first()
            && self.focused == Some(root)
        {
            self.focus_with(*first, self.focus_by_keyboard);
        }
    }

    /// Zero for the window itself, and one more for every popup on top of it.
    fn layer(&self, id: NodeId) -> usize {
        let top = self.ancestors(id).last();
        self.popups.iter().position(|p| Some(p.root) == top).map_or(0, |i| i + 1)
    }

    fn push_popup(&mut self, owner: NodeId, kind: PopupKind, back: Option<NodeId>, scene: Scene) -> NodeId {
        let theme = self.theme_of(owner);
        let root = self.grow(scene, None);
        self.node_mut(root).theme = Some(theme);
        let popup = Popup { root, owner, kind, restore_focus: back };
        // What belongs to something behind a dialog opens behind it as well.
        let layer = self.layer(owner);
        let cover = self.popups.iter().skip(layer).position(Popup::is_dialog).filter(|_| !popup.is_dialog());
        self.popups.insert(cover.map_or(self.popups.len(), |i| layer + i), popup);
        self.request_layout();
        root
    }

    /// How many menus and dialogs are open. They keep keys away from the rest of the window.
    fn blocking(&self) -> usize {
        self.popups.iter().filter(|p| !p.is_attached()).count()
    }

    /// Whether a node is part of an attached popup.
    fn in_attached(&self, id: NodeId) -> bool {
        let top = self.ancestors(id).last();
        self.popups.iter().any(|p| p.is_attached() && Some(p.root) == top)
    }

    fn close_attached(&mut self, which: impl Fn(&Ui, &Popup) -> bool) {
        let gone: Vec<_> = self.popups.iter().filter(|p| p.is_attached() && which(self, p)).map(|p| p.root).collect();
        gone.into_iter().for_each(|p| self.close_popup(p));
    }

    /// Closes attached popups once focus is neither in them nor in their owner.
    fn close_unfocused(&mut self) {
        if self.popups.is_empty() {
            return;
        }
        let near: Vec<_> = self.focused.map_or(Vec::new(), |f| self.origins(f).collect());
        self.close_attached(|_, p| !near.contains(&p.root) && !near.contains(&p.owner));
    }

    /// Closes the popups that a press at `pos` is outside of. Returns whether the press still counts.
    fn close_popups_around(&mut self, pos: Vec2) -> bool {
        while let Some(p) = self.popups.last() {
            let (root, owner, attached) = (p.root, p.owner, p.is_attached());
            if self.covers(root, pos) || p.is_dialog() {
                break;
            }
            if attached {
                if self.hit(pos).is_some_and(|h| self.origins(h).any(|n| n == owner)) {
                    break;
                }
                self.close_popup(root);
                // Something under it may have moved focus or be gone.
                self.layout();
            } else {
                // Menus opened from each other close together.
                while let Some(p) = self.popups.last().filter(|p| matches!(p.kind, PopupKind::Menu(_))) {
                    self.close_popup(p.root);
                }
                return false;
            }
        }
        true
    }

    /// Closes a popup once the signals already on their way have been handled.
    pub(crate) fn close_popup_later(&mut self, popup: NodeId) {
        self.queue.push_back(Queued::ClosePopup(popup));
    }

    pub fn close_popup(&mut self, popup: impl Into<NodeId>) {
        let id = popup.into();
        if let Some(i) = self.popups.iter().position(|p| p.root == id) {
            let p = self.popups.remove(i);
            self.remove(id);
            // If a dialog covers it, that one gives focus back instead.
            if let Some(above) = self.popups.iter_mut().skip(i).find(|p| p.is_dialog()) {
                if above.restore_focus.is_none_or(|f| !self.nodes.contains_key(f)) {
                    above.restore_focus = p.restore_focus;
                }
                return;
            }
            if let Some(f) = p.restore_focus.filter(|f| self.contains(*f)) {
                self.focus_with(f, self.focus_by_keyboard);
            }
        }
    }

    /// Closes every popup. Dialogs stay.
    pub fn close_popups(&mut self) {
        while let Some(p) = self.popups.iter().rev().find(|p| !p.is_dialog()) {
            self.close_popup(p.root);
        }
    }

    /// Whether a popup is open. Dialogs do not count.
    pub fn has_popup(&self) -> bool {
        self.popups.iter().any(|p| !p.is_dialog())
    }

    fn hide_tooltip(&mut self) {
        // Also restarts the delay, so a tooltip does not pop up right after a click.
        self.hover_since = self.now;
        if std::mem::take(&mut self.tooltip_shown) {
            self.request_redraw();
        }
    }

    fn tooltip(&self) -> Option<&str> {
        (self.captured.is_none() && !self.pointer_hidden).then_some(())?;
        let text = self.ancestors(self.hovered?).map(|n| &self.node(n).props.tooltip).find(|t| !t.is_empty())?;
        Some(text)
    }

    // ---- Time ----

    /// Advances the clock: runs timers and closures from other threads, blinks the caret and shows tooltips.
    pub fn tick(&mut self, now: Instant) {
        let blink = |t: Instant, start: Instant| t.saturating_duration_since(start).as_millis() / BLINK.as_millis() % 2;
        if self.blinking && blink(now, self.blink_start) != blink(self.now, self.blink_start) {
            self.request_redraw();
        }
        self.now = now;
        self.inbox.take().into_iter().for_each(|job| job(self));
        let mut due: Vec<_> = self.timers.iter().filter(|(_, t)| t.due <= now).map(|(id, t)| (t.due, id)).collect();
        due.sort();
        for (_, id) in due {
            let Some(mut run) = self.timers.get_mut(id).and_then(|t| t.run.take()) else { continue };
            let again = run(self);
            if let Some(t) = self.timers.get_mut(id) {
                match t.every.filter(|_| again) {
                    Some(step) => {
                        t.run = Some(run);
                        t.due = (t.due + step).max(now);
                    }
                    None => drop(self.timers.remove(id)),
                }
            }
        }
        if self.pointer_hides_at().is_some_and(|at| at <= now) {
            self.hide_pointer();
        }
        if !self.tooltip_shown && self.tooltip().is_some() && now - self.hover_since >= TOOLTIP_DELAY {
            self.tooltip_shown = true;
            self.request_redraw();
        }
        self.flush();
    }

    /// When [`Ui::tick`] next has something to do.
    pub fn next_tick(&self) -> Option<Instant> {
        let blink = self.blinking.then(|| {
            let done = self.now.saturating_duration_since(self.blink_start).as_millis() / BLINK.as_millis();
            self.blink_start + BLINK * (done as u32 + 1)
        });
        let tooltip = (!self.tooltip_shown && self.tooltip().is_some()).then(|| self.hover_since + TOOLTIP_DELAY);
        self.timers.values().map(|t| t.due).chain(blink).chain(tooltip).chain(self.pointer_hides_at()).min()
    }

    pub(crate) fn caret_visible(&mut self) -> bool {
        self.blinking = true;
        (self.now.saturating_duration_since(self.blink_start).as_millis() / BLINK.as_millis()).is_multiple_of(2)
    }

    // ---- Animation ----

    /// How a node is shown right now. It changes with every frame of a tween.
    pub fn look(&self, node: impl Into<NodeId>) -> Look {
        self.looks.get(&node.into()).copied().unwrap_or_default()
    }

    /// Shows a node differently at once, and stops its tween.
    pub fn set_look(&mut self, node: impl Into<NodeId>, look: Look) {
        let id = node.into();
        self.tweens.retain(|t| t.node != id);
        self.put_look(id, look);
    }

    fn put_look(&mut self, id: NodeId, look: Look) {
        if !self.contains(id) || self.look(id) == look {
            return;
        }
        if look == Look::default() {
            self.looks.remove(&id);
        } else {
            self.looks.insert(id, look);
        }
        self.looks_changed = true;
        self.request_redraw();
    }

    /// Changes a node's look over time, from what it is now. A tween the node already has is
    /// replaced, and what it would have done at its end is dropped.
    ///
    /// ```
    /// # use std::time::Duration;
    /// # use pleach::prelude::*;
    /// # fn build(ui: &mut Ui, bar: NodeId) {
    /// let gone = Look { opacity: 0.0, ..Look::default() };
    /// ui.tween(bar, Tween::new(gone, Duration::from_millis(200)).then(move |ui| ui.hide(bar)));
    /// # }
    /// ```
    ///
    /// The look stays when the tween is over, so showing that node again takes a tween back to
    /// [`Look::default`] as well.
    pub fn tween(&mut self, node: impl Into<NodeId>, tween: Tween) {
        let id = node.into();
        if !self.contains(id) {
            return;
        }
        self.tweens.retain(|t| t.node != id);
        let t = Running { node: id, from: self.look(id), start: None, tween };
        if self.motion && !self.minimized {
            self.tweens.push(t);
        } else {
            self.finish(t);
        }
        self.request_redraw();
    }

    fn finish(&mut self, t: Running) {
        self.put_look(t.node, t.tween.to);
        self.queue.extend(t.tween.then.map(Queued::Call));
    }

    /// Runs `f` before every frame, with the time since the last one, until it returns `false`.
    /// Until then, frames are drawn as fast as the screen shows them.
    ///
    /// It also runs when motion is turned off. Check [`Ui::motion`] if it only decorates.
    pub fn on_frame(&mut self, f: impl FnMut(&mut Ui, Duration) -> bool + 'static) {
        self.on_frame.push(OnFrame { run: Box::new(f), last: None });
        self.request_redraw();
    }

    /// Whether tweens and the transitions of widgets take time. If not, they jump to their end.
    /// [`App`](crate::App) starts with what the desktop is set to.
    pub fn set_motion(&mut self, on: bool) {
        self.motion = on;
        if !on {
            self.finish_all();
        }
    }

    fn finish_all(&mut self) {
        std::mem::take(&mut self.tweens).into_iter().for_each(|t| self.finish(t));
        self.request_redraw();
    }

    pub fn motion(&self) -> bool {
        self.motion
    }

    /// Whether the next frame will differ from this one without anything else happening.
    pub(crate) fn is_moving(&self) -> bool {
        let lively = self.motion && self.lively.is_some();
        !self.minimized && (!self.tweens.is_empty() || !self.on_frame.is_empty() || self.smoothing || lively)
    }

    /// See [`Cx::smooth`].
    pub(crate) fn smooth(&mut self, id: NodeId, key: (&'static str, usize), to: Value) -> Value {
        let time = self.theme_of(id).transition;
        if !self.motion || time.is_zero() {
            return to;
        }
        let (now, frame) = (self.now, self.frame);
        let known = &mut self.node_mut(id).smooth;
        let i = known.iter().position(|s| s.key == key).unwrap_or_else(|| {
            known.push(Smooth::new(key, to.clone()));
            known.len() - 1
        });
        let (value, moving) = known[i].step(to, now, time, frame);
        self.smoothing |= moving;
        value
    }

    /// Lets widgets start from their new look in the next frame, as if they had just appeared.
    fn skip_transitions(&mut self) {
        self.frame += 1;
    }

    /// Moves everything on to the current time.
    fn animate(&mut self) {
        let now = self.now;
        for mut t in std::mem::take(&mut self.tweens) {
            let (look, done) = t.step(now);
            if done {
                self.finish(t);
            } else {
                self.put_look(t.node, look);
                self.tweens.push(t);
            }
        }
        for mut f in std::mem::take(&mut self.on_frame) {
            let passed = f.last.replace(now).map_or(Duration::ZERO, |last| now.saturating_duration_since(last));
            if (f.run)(self, passed) {
                self.on_frame.push(f);
            }
        }
    }

    /// Where the looks of a node and everything around it put its points.
    fn placement(&self, id: NodeId) -> Placement {
        if self.looks.is_empty() {
            return Placement::NONE;
        }
        let looks = self.ancestors(id).filter_map(|n| Some(self.looks.get(&n)?.placement(self.rect(n))));
        looks.fold(Placement::NONE, |inner, outer| outer.around(inner))
    }

    /// Whether a node is seen at this point of the window, as far as its own rectangle goes.
    fn covers(&self, id: NodeId, p: Vec2) -> bool {
        self.rect(id).contains(self.placement(id).undo(p))
    }

    // ---- Painting ----

    /// Whether anything changed since the last [`Ui::paint`]. Never while the window is minimised.
    pub fn needs_redraw(&self) -> bool {
        !self.minimized && (self.needs_redraw || self.needs_layout)
    }

    /// Asks a [`GlView`] for a new frame. This draws the window again without a new layout, so it
    /// suits content that moves all the time.
    ///
    /// A hidden view draws once it is visible again. A view that has been removed is ignored, since
    /// the request may come from another thread.
    pub fn redraw_view(&mut self, view: Handle<GlView>) {
        let Some(n) = self.nodes.get(view.id) else { return };
        if let Some(v) = n.get::<GlView>() {
            v.surface.0.stale.set(true);
        }
        if n.placed == self.pass {
            self.request_redraw();
        }
    }

    /// Passes on what went wrong while views were set up.
    pub(crate) fn views_failed(&mut self, failures: Vec<(NodeId, String)>) {
        for (node, message) in failures {
            self.emit_from(node, GlView::FAILED.name(), message);
        }
    }

    /// Draws the whole interface into a list for a renderer.
    pub fn paint(&mut self) -> DrawList {
        self.animate();
        self.layout();
        if std::mem::take(&mut self.looks_changed) {
            self.update_hover();
        }
        self.flush();
        self.layout();
        self.needs_redraw = false;
        self.smoothing = false;
        self.frame += 1;
        self.blinking = false;
        self.text.end_frame();
        let mut p = Painter::new(Rect::at(Vec2::ZERO, self.size));
        self.paint_node(self.root, &mut p);
        for i in 0..self.popups.len() {
            if self.popups[i].is_dialog() {
                p.fill(Rect::at(Vec2::ZERO, self.size), BACKDROP);
            }
            self.paint_node(self.popups[i].root, &mut p);
        }
        if self.tooltip_shown {
            self.paint_tooltip(&mut p);
        }
        if let Some(d) = self.drag.as_ref().filter(|d| !d.label.is_empty())
            && let Some(from) = d.from()
        {
            let (text, from) = (d.label.clone(), from);
            self.paint_note(&mut p, &text, from);
        }
        self.images.skip_unseen(self.frame);
        // Pictures that were there at once have told so.
        self.flush();
        if let Some(last) = self.lively.filter(|_| self.motion) {
            self.shader_time += self.now.saturating_duration_since(last).as_secs_f64();
        }
        p.list.time = self.shader_time as f32;
        self.lively = (p.lively && self.motion).then_some(self.now);
        self.needs_redraw |= self.is_moving();
        p.list
    }

    /// Gives a shader new code, wherever it is in use. If there is a mistake in it, the last code
    /// that worked goes on. Together with [`Ui::watch_file`] this shows changes as they are saved.
    pub fn set_shader(&mut self, shader: &Shader, source: impl Into<String>) {
        shader.replace(source.into());
        self.request_redraw();
    }

    /// Calls `f` with what the graphics driver says about a shader with a mistake, the first time it
    /// is drawn. Without this, it goes to the standard error output.
    pub fn on_shader_error(&mut self, f: impl FnMut(&mut Ui, &Shader, &str) + 'static) {
        self.on_shader_error = Some(Box::new(f));
    }

    pub(crate) fn shaders_failed(&mut self, failures: Vec<(Shader, String)>) {
        for (shader, message) in failures {
            if let Some(mut f) = self.on_shader_error.take() {
                f(self, &shader, &message);
                self.on_shader_error.get_or_insert(f);
            } else {
                eprintln!("pleach: {message}");
            }
        }
    }

    /// Counts up with every frame.
    pub(crate) fn frame(&self) -> u64 {
        self.frame
    }

    /// Hands over a picture that the node may have waited for.
    pub(crate) fn give_picture(&mut self, node: NodeId, source: &ImageSource, result: &Result<Picture, String>) {
        let Some(n) = self.nodes.get_mut(node) else { return };
        let Some(w) = n.get_mut::<TextureRect>().filter(|w| w.get_source().as_ref() == Some(source)) else { return };
        match (w.receive(result), result) {
            (false, _) => {}
            (true, Ok(p)) => self.emit_from(node, TextureRect::LOADED.name(), p.size),
            (true, Err(e)) => self.emit_from(node, TextureRect::LOAD_FAILED.name(), e.clone()),
        }
        self.request_redraw();
    }

    pub(crate) fn reload_pictures(&mut self, source: &ImageSource) {
        let all = self.nodes.values_mut().filter_map(|n| n.get_mut::<TextureRect>());
        all.filter(|w| w.get_source().as_ref() == Some(source)).for_each(TextureRect::reload);
    }

    fn paint_node(&mut self, id: NodeId, p: &mut Painter) {
        let n = self.node(id);
        let (rect, disabled, children) = (n.rect, n.props.disabled, n.children.clone());
        let Some(w) = n.widget.as_deref() else { return };
        let (clips, ring) = (w.clips(), w.focus_ring());
        let look = self.look(id);
        if !look.is_visible() {
            return;
        }
        let before = p.enter(look, rect, self.scale);
        let seen = rect.intersect(p.clip());
        if n.placed != self.pass || (clips && (seen.w <= 0.0 || seen.h <= 0.0)) {
            return p.leave(before);
        }
        let dimmed = p.dimmed;
        if disabled && !dimmed {
            p.alpha *= 0.45;
            p.dimmed = true;
        }
        // Leaves room for shadows and other small things drawn past the edges.
        let near = rect.inset(-32.0).intersect(p.clip());
        let seen = near.w > 0.0 && near.h > 0.0;
        if seen {
            self.run(id, |w, cx| w.draw(cx, p));
        }
        if clips {
            p.push_clip(rect);
        }
        children.into_iter().for_each(|c| self.paint_node(c, p));
        if clips {
            p.pop_clip();
        }
        if seen {
            self.run(id, |w, cx| w.draw_over(cx, p));
        }
        if ring && self.focused == Some(id) && self.focus_by_keyboard {
            let t = self.theme_of(id);
            let r = if t.radius > 0.0 { t.radius + 3.0 } else { 0.0 };
            p.rounded(rect.inset(-3.0), [r; 4], Color::TRANSPARENT, t.palette.accent, 2.0);
        }
        p.dimmed = dimmed;
        p.leave(before);
    }

    fn paint_tooltip(&mut self, p: &mut Painter) {
        if let (Some(text), Some(over)) = (self.tooltip().map(String::from), self.hovered) {
            self.paint_note(p, &text, over);
        }
    }

    /// A little text next to the pointer, in the theme of a node.
    fn paint_note(&mut self, p: &mut Painter, text: &str, node: NodeId) {
        let Some(at) = self.pointer else { return };
        let theme = self.theme_of(node);
        let style = theme.style(Part::Tooltip, "", State::default());
        let font = theme.font_for(&style);
        let t = self.text.layout(text, &font, Some(320.0));
        let size = t.size() + style.padding.size();
        let mut pos = at + vec2(10.0, 20.0);
        if pos.y + size.y > self.size.y {
            pos.y = at.y - size.y - 6.0;
        }
        pos.x = pos.x.min(self.size.x - size.x - 4.0).max(4.0);
        let rect = Rect::at(pos, size).snapped(self.scale);
        p.style(rect, &style);
        p.text(&t, rect.pos() + vec2(style.padding.left, style.padding.top), style.text);
    }
}

fn missing_state<S>() -> ! {
    panic!("no state of type {} was stored with Ui::insert_state, or it is in use", short_type_name::<S>())
}

impl Node {
    fn new(s: Scene, parent: Option<NodeId>) -> Self {
        Node {
            props: s.props,
            focusable: s.widget.focusable(),
            widget: Some(s.widget),
            parent,
            children: Vec::new(),
            rect: Rect::ZERO,
            placed: 0,
            min: None,
            assumed_width: None,
            theme: None,
            smooth: Vec::new(),
        }
    }

    fn get<T: Widget>(&self) -> Option<&T> {
        let w: &dyn Any = self.widget.as_deref()?;
        w.downcast_ref()
    }

    fn get_mut<T: Widget>(&mut self) -> Option<&mut T> {
        let w: &mut dyn Any = self.widget.as_deref_mut()?;
        w.downcast_mut()
    }
}

impl<T: Widget> Index<Handle<T>> for Ui {
    type Output = T;

    fn index(&self, h: Handle<T>) -> &T {
        self.node(h.id).get().expect("this widget is busy handling an event")
    }
}

impl<T: Widget> IndexMut<Handle<T>> for Ui {
    fn index_mut(&mut self, h: Handle<T>) -> &mut T {
        self.request_layout();
        let w: &mut dyn Any = self.node_mut(h.id).widget.as_deref_mut().expect("this widget is busy handling an event");
        w.downcast_mut().expect("a handle always matches its widget")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Control, Setup};

    #[test]
    fn zooming_in_stops_when_the_content_would_leave_the_screen() {
        let mut ui = Ui::new();
        ui.resize(vec2(300.0, 200.0), 1.0);
        ui.screen = Some(vec2(800.0, 600.0));
        let root = ui.root();
        ui.add(root, Control.min_size((280.0, 320.0)));
        (0..20).for_each(|_| ui.step_zoom(true));
        // 320 pixels fit 1.875 times into 600.
        assert_eq!(ui.zoom(), 1.75);
        ui.step_zoom(false);
        assert_eq!(ui.zoom(), 1.5);
    }
}
