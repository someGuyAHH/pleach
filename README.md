# Pleach

A desktop GUI library for Rust, built around a node tree in the style of Godot's Control nodes. You nest containers, set a few layout flags, and connect signals to closures. It draws everything itself with OpenGL 3.3.

![A texture import tool with a file list, a form and a progress bar](docs/importer.png)

```rust,no_run
use pleach::prelude::*;

fn main() -> pleach::Result {
    App::new("Hello").size(400, 200).run(|ui| {
        let root = ui.root();
        let center = ui.add(root, CenterContainer);
        let column = ui.add(center, VBoxContainer::new());
        let label = ui.add(column, Label::new("Not pressed yet").align(Align::Center));
        let button = ui.add(column, Button::new("Press me").variation("primary"));

        let mut count = 0;
        ui.connect(button, Button::PRESSED, move |ui, _| {
            count += 1;
            ui[label].set_text(format!("Pressed {count} times"));
        });
    })
}
```

The examples are small complete programs:

```text
cargo run --example hello
cargo run --example preview     a page for every node, with a live log of its signals
cargo run --example importer    a desktop tool with a form and a job
cargo run --example gallery     the widgets side by side, in every theme
cargo run --example overlay     anchored panels over a picture, as in a game
cargo run --example glview      your own OpenGL scene, driven from another thread
cargo run --example animation   tweens, smooth widgets, suggestions and shortcuts
```

## The tree

`Ui` owns every node. `ui.add` returns a typed handle, and `ui[handle]` reaches the widget behind it. Handles are small and `Copy`, so closures can keep as many as they like.

The `scene!` macro describes a whole tree. Widgets get their settings as fields, and an iterator after `..` adds one child per item:

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, recent: &[&str]) {
    let root = ui.root();
    let form = ui.add(root, scene! {
        VBoxContainer {
            Label { text: "Open a project", variation: "heading" }
            LineEdit { name: "Path", placeholder: "Folder" }
            ..recent.iter().map(|r| scene! { Button { text: *r, variation: "flat" } }),
            HBoxContainer {
                align: Align::End,
                Button { name: "Open", text: "Open", variation: "primary" }
            }
        }
    });

    let path: Handle<LineEdit> = ui.get(form, "Path");
    let open: Handle<Button> = ui.get(form, "Open");
    ui.connect(open, Button::PRESSED, move |ui, _| println!("{}", ui[path].get_text()));
}
```

`ui.get` panics with a clear message if the name or the type is wrong. `ui.find` returns an `Option` instead.

`ui.reparent(node, parent)` moves a node and everything in it to another parent. Handles, connections and focus survive the move. `ui.move_to(node, index)` changes its place among its siblings.

## Layout

Minimum sizes travel up the tree and rectangles come back down. A node never gets less room than it needs, and neither does the window.

| Setting | Meaning |
| --- | --- |
| `h`, `v` | Where the node sits in its slot: `Align::Fill` (the default), `Start`, `Center` or `End` |
| `h_expand`, `v_expand` | The slot takes a share of the spare room |
| `stretch_ratio` | How big that share is, compared with other expanding siblings |
| `min_size` | A lower limit on top of what the widget needs |
| `anchor`, `anchor_margin` | Which edges to stick to, for children of a plain `Control` |

Containers: `HBoxContainer`, `VBoxContainer`, `GridContainer`, `FlowContainer`, `MarginContainer`, `PanelContainer`, `CenterContainer`, `HSplitContainer`, `VSplitContainer`, `ScrollContainer` and `TabContainer`. A `Control` places its children by their anchors.

Widgets: `Label`, `Button`, `CheckBox`, `Switch`, `OptionButton`, `LineEdit`, `TextEdit`, `SpinBox`, `HSlider`, `VSlider`, `ProgressBar`, `ItemList`, `VirtualList`, `PopupMenu`, `TextureRect`, `IconRect`, `GlView`, `ColorRect`, `HSeparator` and `VSeparator`.

The [node reference](docs/nodes.md) has the settings, signals, keys and an example for each of them.

## Signals, state and timers

A signal belongs to a widget type, so the compiler checks what its handler receives. Handlers run after the event that caused them has finished, and may change anything, including removing the widget that sent the signal. Setting a value from code never sends a signal, so two widgets can keep each other up to date without looping.

`ui.on_pointer_over(node, |ui, over| ...)` tells when the pointer gets over a node or anything inside it, and when it leaves. A hidden pointer counts as gone, so together with `ui.hide_pointer_after` it can show and hide the controls of a video.

`ui.shortcut(Mods::CTRL + Key::Char('f'), |ui| ...)` runs something when a key is pressed, whatever has focus. Plain keys don't count while the user types in a text field.

Keep your program's data in the `Ui` and reach it from any handler:

```rust
use std::time::Duration;
use pleach::prelude::*;

struct Document { name: String, saved: bool }

fn build(ui: &mut Ui) {
    ui.insert_state(Document { name: "Untitled".into(), saved: true });
    let root = ui.root();
    let title = ui.add(root, LineEdit::new("Untitled"));

    ui.connect(title, LineEdit::TEXT_CHANGED, |ui, text| {
        let doc = ui.state_mut::<Document>();
        doc.name = text;
        doc.saved = false;
    });

    // Autosave. Returning true keeps the timer going.
    ui.every(Duration::from_secs(30), |ui| {
        ui.state_mut::<Document>().saved = true;
        true
    });
}
```

The window is only redrawn when something changes, and the program sleeps the rest of the time.

## Animation

A `Look` is how a node and everything in it is shown: its opacity, offset and scale. It needs no new layout, and clicks go to what is seen. A `Tween` changes it over time:

```rust
use std::time::Duration;
use pleach::prelude::*;

fn fade(ui: &mut Ui, controls: NodeId, visible: bool) {
    let time = Duration::from_millis(200);
    if visible {
        ui.show(controls);
        ui.tween(controls, Tween::new(Look::default(), time));
    } else {
        let gone = Look { opacity: 0.0, offset: vec2(0.0, 12.0), ..Look::default() };
        ui.tween(controls, Tween::new(gone, time).ease(Ease::In).then(move |ui| ui.hide(controls)));
    }
}
```

A new tween starts from where the last one got to. For anything else that moves, `ui.on_frame(|ui, passed| ...)` runs before every frame until it returns `false`.

Hovering, pressing and switching change over the theme's `transition`, which is 120 milliseconds. A widget of your own can do the same with `cx.smooth` and `cx.smooth_style`.

Frames are only drawn while something moves, and never while the window is minimised. `ui.on_minimized(|ui, minimized| ...)` tells when that changes, so you can stop other work nobody sees. If the desktop is set to show no animations, everything jumps to its end. `ui.set_motion` changes that.

## Other threads

A `Ui` stays on one thread. For slow work, take a `Remote` to another thread and send the result back:

```rust
use std::thread;
use pleach::prelude::*;

fn build(ui: &mut Ui) {
    let root = ui.root();
    let label = ui.add(root, Label::new("Counting"));
    let remote = ui.remote();
    thread::spawn(move || {
        let files = std::fs::read_dir(".").map_or(0, |d| d.count());
        remote.run(move |ui| ui[label].set_text(format!("{files} files")));
    });
}
```

`run` never waits. It queues the closure, wakes the window, and returns `false` once the window has closed. Closures run in order, and however many are waiting, the window is redrawn once. The label in the example might be gone by the time its closure runs, so check with `ui.contains` if you remove nodes.

## The window

`ui.set_fullscreen(true)` covers the screen and `ui.is_fullscreen()` tells whether it does. `ui.hide_pointer()` hides the pointer until it moves or a button is pressed, and `ui.hide_pointer_after(Duration::from_secs(2))` does so whenever it has been still for that long. `ui.raise()` brings the window to the front. `ui.set_title` and `ui.quit` do what they say.

`ui.on_focus(|ui, focus| ...)` tells when the window gets the focus (`true`) or loses it to another window (`false`), for example to pause an effect while the user is in a game. It also runs once when the window opens. In tests, `gain_focus` and `lose_focus` of the `Harness` do the same.

Files dragged in from another program arrive with `ui.on_file_drop`, all files of one drop together:

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui) {
    let root = ui.root();
    let hint = ui.add(root, Label::new("Drop files here"));
    ui.on_file_drop(move |ui, drop| match drop {
        FileDrop::Hovered(files) => ui[hint].set_text(format!("Files to add: {}", files.len())),
        FileDrop::Left => ui[hint].set_text("Drop files here"),
        FileDrop::Dropped(files) => ui[hint].set_text(format!("Files added: {}", files.len())),
    });
}
```

This works on X11, Windows and macOS, but not on Wayland. It also runs while a dialog is open. On X11, rows of a `VirtualList` can take the files themselves, see `accepts_files`.

To save something before the window closes, or to ask first, use the hook:

```rust
use pleach::prelude::*;

struct Document { saved: bool }

fn build(ui: &mut Ui) {
    ui.insert_state(Document { saved: false });
    let root = ui.root();
    let warning = ui.add(root, Label::new("Save your work, or close again to lose it.").visible(false));
    ui.before_close(move |ui| {
        let close = ui.state::<Document>().saved || ui.props(warning).visible;
        ui.show(warning);
        close // false keeps the window open
    });
}
```

It also runs for `ui.quit()`, but what it returns then makes no difference.

`ui.open_dialog(node)` shows a node in the middle of the window, dims everything behind it and keeps the mouse, the keys and focus inside until `ui.close_dialog` or Escape. See [Dialogs](docs/nodes.md#dialogs).

## Zoom

Every app can be zoomed from 50% to 300% with Ctrl+Plus and Ctrl+Minus, and Ctrl+0 goes back to normal. Nothing needs to be set up. The whole interface is laid out again at the new size, so text stays sharp. The window grows when the content needs more room, and zooming in stops when it would no longer fit on the screen.

`ui.zoom()` and `ui.set_zoom(1.25)` do the same from code, for example to remember the zoom between runs. A focused widget that uses these keys itself gets them first.

## Themes

`Theme::ledger()` is the default. `ember()` is calmer, with a vivid red on near-black or warm off-white. `petrol()`, `brick()` and `pebble()` look quite different again. All of them have a light and a dark palette and follow the desktop unless you choose a mode.

```rust
use pleach::prelude::*;

let theme = Theme::ledger()
    .accent(Color::hex(0x2f4fc0))
    .mode(ColorMode::Dark)
    .corner_radius(4.0)
    .font("Noto Sans", 15.0)
    .part(Part::Button, |theme, state, style| {
        style.padding = Sides::xy(18.0, 0.0);
        if state.hovered {
            style.border = theme.palette.accent;
        }
    })
    .variation("danger", |theme, part, _, style| {
        if part == Part::Button {
            style.text = theme.palette.accent;
        }
    });
```

`part` changes every widget of a kind, in any state. What you leave alone stays as the theme has it. `variation` gives a look a name.

Pass the theme to `App::theme`, or to `ui.set_theme` while running. `ui.set_theme_for` covers one part of the tree. A node picks a variation by name with `variation`: `primary` and `flat` for buttons, and `heading` and `muted` for labels, are built in. For a one-off change, set `style` on the node.

A style has a fill, which can change into a second colour towards the bottom (`gradient`), a border, round corners, padding and a shadow. Corners and sides can all be the same or differ:

```rust
use pleach::prelude::*;

let card = StyleOverride {
    gradient: Some(Color::hex(0xe8e4e2)),
    radius: Some(Corners::new(8.0, 8.0, 0.0, 0.0)),
    border_width: Some(Sides::new(0.0, 0.0, 0.0, 2.0)),
    padding: Some(16.0.into()),
    shadow: Some(Shadow { color: Color::BLACK.fade(0.2), offset: vec2(0.0, 2.0), blur: 6.0, spread: 0.0 }),
    ..StyleOverride::default()
};
let panel = PanelContainer::new().style(card);
```

### Theme files

A theme can also be a text file. With `watch_file`, the window changes whenever you save it:

```rust,no_run
use pleach::prelude::*;

fn build(ui: &mut Ui) {
    ui.watch_file("my.theme", |ui, text| match text.and_then(|t| Ok(Theme::parse(&t)?)) {
        Ok(theme) => ui.set_theme(theme),
        // The last good one stays.
        Err(e) => eprintln!("my.theme: {e}"),
    });
}
```

```ini
# What the whole theme shares comes first.
base = petrol
accent = #0d6672
radius = 5

[button]
gradient = raised, mix(raised, ink, 4%)
padding = 0 16

[button:hover]
fill = mix(raised, accent, 14%)

[button.danger]
text = accent
```

- **Top:** `base` (`ledger`, `ember`, `petrol`, `brick` or `pebble`), `mode` (`system`, `light` or `dark`), `accent` (one colour, or one for light and one for dark), `light` and `dark` (four colours: background, raised surface, field, text), `font`, `font_size`, `radius`, `border`, `control_height`, `gap`, `buttons` (`outlined`, `raised` or `filled`) and `transition` in milliseconds.
- **Sections:** `[part]`, `[part:state]` or `[part.variation]`, also combined, like `[row:on:hover]`. The parts are `button`, `field`, `panel`, `popup`, `tooltip`, `item`, `row`, `label`, `check`, `track`, `groove`, `progress`, `thumb`, `scroll_thumb` and `tab`. The states are `hover`, `pressed`, `focused`, `disabled` and `on`. If several sections fit, the later one wins.
- **In a section:** `fill`, `gradient` (top, bottom), `border`, `border_width`, `radius`, `padding` (makes the line and handle of a slider smaller), `lip`, `shadow` (colour, x, y, blur, spread), `text`, `bold` (`yes` or `no`) and `font_size`. Sides and corners take one value or go clockwise from the top. Two values mean top and bottom, then left and right.
- **Colours:** `#rrggbb`, `#rrggbbaa`, `white`, `black`, `transparent`, or one from the palette: `panel`, `raised`, `field`, `ink`, `muted`, `line`, `edge`, `accent` and `on_accent`. `mix(a, b, 20%)` blends two, and `fade(a, 20%)` makes one see-through.

A line that starts with `#` is a comment. A mistake gives an error with the number of its line.

### Shaders

A `Shader` is a function in GLSL that decides the colour of every pixel of a box or a picture. A `Material` is a shader with values for its uniforms. Put it in a style, for one node or in a theme, or give it to a `TextureRect`:

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let waves = Shader::new(
        "uniform vec3 tint;

        vec4 paint(vec2 uv, vec4 base) {
            float wave = 0.5 + 0.5 * sin(uv.x * 6.0 + time);
            return vec4(mix(base.rgb, tint, wave * 0.4), base.a);
        }",
    );
    let material = Material::new(&waves).set("tint", Color::hex(0xff2e2e));
    let banner = StyleOverride { material: Some(material), ..StyleOverride::default() };
    ui.add(parent, PanelContainer::new().style(banner));
}
```

`uv` goes from 0 at the top left to 1 at the bottom right, and `base` is the colour without the shader. There is also `size`, in logical pixels, and `time`, in seconds. Round corners, borders, clipping and fading still work as usual.

A shader that uses `time` is drawn at the full frame rate while it can be seen. It stands still while the window is minimised or motion is off. For fewer frames, or to pause it, use a uniform of your own instead of `time`, and change it from a timer.

If a shader has a mistake, the normal colours are drawn and `ui.on_shader_error` tells what is wrong. `ui.set_shader` gives a shader new code while it is in use, and keeps the old code if the new one does not work. With `ui.watch_file`, that happens whenever you save it.

The default font is Atkinson Hyperlegible Next, which is included.

Letters that the theme's font does not have come from the fonts installed on the computer. Finding them can take seconds the first time, so that happens on another thread: those letters stay blank until then, and the rest of the window goes on. If you expect such text, for example Japanese titles, call `ui.load_system_fonts()` at the start.

## Your own widgets

Implement `Widget`. Every method has a default, so a widget can be as small as this:

```rust
use pleach::prelude::*;

/// Five squares to rate something with.
#[derive(Default)]
struct Rating { value: usize }

impl Rating {
    const CHANGED: Signal<Rating, usize> = Signal::new("changed");

    fn square(rect: Rect, i: usize) -> Rect {
        Rect::new(rect.x + i as f32 * 24.0, rect.y, 20.0, 20.0)
    }
}

impl Widget for Rating {
    fn min_size(&mut self, _: &mut Cx) -> Vec2 {
        vec2(116.0, 20.0)
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        for i in 0..5 {
            let style = cx.style(Part::Check, State { on: i < self.value, ..cx.state() });
            p.style(Self::square(cx.rect(), i), &style);
        }
    }

    fn event(&mut self, cx: &mut Cx, event: &Event) -> bool {
        let Event::Press { pos, .. } = event else { return false };
        let Some(i) = (0..5).find(|i| Self::square(cx.rect(), *i).contains(*pos)) else { return false };
        self.value = i + 1;
        cx.emit(Self::CHANGED, self.value);
        cx.redraw();
        true
    }
}
```

It can now go anywhere a built-in widget can, with the same settings: `ui.add(root, Rating::default().h(Align::Center).tooltip("Your rating"))`. A container is a widget that also implements `arrange` and gives each child a rectangle with `cx.place_in`.

## Your own OpenGL

A `GlView` is a node whose content you draw yourself, for example a video player or a 3D scene. Implement `GlContent`, which is called with the window's context, and call `ui.redraw_view(view)` for each new frame. That skips the layout, and the rest of the interface is drawn around and on top of it as usual. See [GlView](docs/nodes.md#glview) for the details.

## Testing an interface

`testing::Harness` runs an interface without a window or a graphics driver. It has its own clock, so tests with timers are instant.

```rust
use pleach::{prelude::*, testing::Harness};

let mut t = Harness::new(400.0, 300.0);
let root = t.ui.root();
let check = t.ui.add(root, CheckBox::new("Remember me"));
t.click(check);
assert!(t.ui[check].get_on());
```

`render::Headless` draws the same `Ui` into an image, for comparing screenshots. It needs EGL, so it is not available on macOS.

## If you know Godot

| Godot | Pleach |
| --- | --- |
| `size_flags_horizontal`: Fill, Shrink Begin, Center, End | `h`: `Align::Fill`, `Start`, `Center`, `End` |
| Expand, `size_flags_stretch_ratio` | `h_expand`, `v_expand`, `stretch_ratio` |
| `custom_minimum_size` | `min_size` |
| Anchor presets | `anchor`, `anchor_margin` |
| `$Path`, `%Name` | `ui.get(scope, "Name")` |
| `button.pressed.connect(f)` | `ui.connect(button, Button::PRESSED, f)` |
| `theme_type_variation` | `variation` |
| Theme overrides | `style` |
| `_draw`, `_gui_input`, `_get_minimum_size` | `draw`, `event`, `min_size` |
| `accept_event()` | Return `true` from `event` |
| `mouse_filter = Ignore` | `catches_mouse` returns `false` |
| `queue_free()` | `ui.remove(node)` |
| `reparent()`, `move_child()` | `ui.reparent`, `ui.move_to` |
| `Timer` | `ui.after`, `ui.every` |
| `content_scale_factor` | `ui.set_zoom` |
| `call_deferred` from a thread | `remote.run` |
| `NOTIFICATION_WM_CLOSE_REQUEST` | `ui.before_close` |
| `files_dropped` | `ui.on_file_drop` |

## Limits

- Tested on Linux, with X11 and Wayland. It compiles for Windows and macOS, but has not been run there.
- `ui.is_minimized` does not work on Wayland, which does not tell. On X11 it can be a quarter of a second late.
- On X11, `ui.is_fullscreen` does not notice when the desktop itself changes it, for example through a window menu.
- A `GlView` is always opaque, and cannot get at the native display, which some kinds of hardware video decoding need.
- All rows of a `VirtualList` have the same height. Past about 200,000 rows it no longer scrolls pixel by pixel.
- What is dragged can only be dropped on a `VirtualList`, and not in another window or application.
- Files cannot be dropped into the window on Wayland, which winit 0.30 does not support. On X11 links are followed, and one missing file or name that is not UTF-8 makes the whole drop go unnoticed.
- Pictures from an `ImageSource` are not animated, and there is no network code: download files yourself.
- A shader sees its own box or picture, not what is behind it. Every switch to another material costs a draw call.
- Theme files cannot name shaders. Set those from code.
- One window per application. Menus, dialogs and tooltips are drawn inside it, so they cannot reach past its edge.
- No screen reader support or right-to-left editing.
- Parts of a node that overlap show through each other while it fades. Text in a scaled node is a little soft.

## Development

```text
cargo test                                          everything
PLEACH_SHOTS=/some/folder cargo test --test render  also saves pictures of the examples
```

The drawing tests need a driver with EGL and skip themselves without one.

## License

MIT, see [LICENSE](LICENSE). The included font, Atkinson Hyperlegible Next, is under the SIL Open Font License, in [assets/fonts/OFL.txt](assets/fonts/OFL.txt).
