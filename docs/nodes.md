# Node reference

Every built-in node: what it's for, its settings, its signals and how people use it. The [README](../README.md) covers the library as a whole, including themes, state, timers and writing your own widgets.

To see them all working, run `cargo run --example preview`.

| Input | Display | Containers |
| --- | --- | --- |
| [Button](#button) | [Label](#label) | [Control](#control) |
| [CheckBox](#checkbox) | [ProgressBar](#progressbar) | [HBoxContainer](#hboxcontainer) |
| [Switch](#switch) | [TextureRect](#texturerect) | [VBoxContainer](#vboxcontainer) |
| [OptionButton](#optionbutton) | [IconRect](#iconrect) | [GridContainer](#gridcontainer) |
| [LineEdit](#lineedit) | [ColorRect](#colorrect) | [MarginContainer](#margincontainer) |
| [TextEdit](#textedit) | [HSeparator](#hseparator) | [PanelContainer](#panelcontainer) |
| [SpinBox](#spinbox) | [VSeparator](#vseparator) | [CenterContainer](#centercontainer) |
| [HSlider](#hslider) | [GlView](#glview) | [HSplitContainer](#hsplitcontainer) |
| [VSlider](#vslider) | | [VSplitContainer](#vsplitcontainer) |
| [ItemList](#itemlist) | | [ScrollContainer](#scrollcontainer) |
| [PopupMenu](#popupmenu) | | [TabContainer](#tabcontainer) |
| [VirtualList](#virtuallist) | | [FlowContainer](#flowcontainer) |

## Using any node

### Settings

Unless an entry says otherwise, a setting called `text` comes with three methods:

| Method | Use |
| --- | --- |
| `.text(value)` | While building, chained |
| `ui[node].set_text(value)` | Later |
| `ui[node].get_text()` | To read it |

Inside `scene!`, write the setting as a field: `Button { text: "Save" }`. A scene starts from the widget's default, not from its `new`. Where the two differ, the entry says so.

Settings listed as optional accept the plain value or `None`, so both `.gap(4.0)` and `.gap(None)` work.

### Settings every node has

Chain these after the widget's own settings, or use them as fields in `scene!`. To change one later, use `ui.props_mut(node)`.

| Setting | Default | Meaning |
| --- | --- | --- |
| `name` | empty | For `ui.get` and `ui.find`, and the title of a tab |
| `visible` | `true` | Hidden nodes take no space. Also `ui.show` and `ui.hide` |
| `disabled` | `false` | Fades the node and everything in it, and ignores the user. Also `ui.set_disabled` |
| `h`, `v` | `Align::Fill` | Position in its slot: `Fill`, `Start`, `Center`, `End` |
| `h_expand`, `v_expand` | `false` | Take a share of the spare room |
| `stretch_ratio` | `1.0` | Size of that share, next to other expanding siblings |
| `min_size` | zero | Lower limit, as `(width, height)` |
| `anchor` | `TopLeft`, `0.0` | Place inside a [Control](#control). Chained, it also takes the margin: `.anchor(Anchor::Center, 0.0)`. In `scene!`, the margin is a separate field, `anchor_margin` |
| `variation` | empty | A named look from the theme |
| `tooltip` | empty | Text shown when the pointer rests on the node |
| `style` | no changes | A `StyleOverride` for this node only, also with a shader as its `material` |

The pointer passes straight through labels, pictures, separators, progress bars and most containers, so a tooltip on one of those never shows for that node itself. A tooltip on a container does show while the pointer is over a button or other input inside it.

### Signals

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let mute = ui.add(parent, CheckBox::new("Mute"));
    ui.connect(mute, CheckBox::TOGGLED, |_, on| println!("{on}"));
}
```

Signals are sent when the **user** does something. Calling `set_...` never sends one. `ui.connect` returns a `Connection`, which `ui.disconnect` accepts.

| Node | Signal | Value | Sent when |
| --- | --- | --- | --- |
| Button | `PRESSED` | `()` | Clicked |
| CheckBox, Switch | `TOGGLED` | `bool` | Turned on or off |
| OptionButton | `ITEM_SELECTED` | `usize` | A choice is picked, even the current one |
| LineEdit | `TEXT_CHANGED` | `String` | Every edit |
| LineEdit | `SUBMITTED` | `String` | Enter |
| TextEdit | `TEXT_CHANGED` | `String` | Every edit |
| SpinBox | `VALUE_CHANGED` | `f32` | Stepped, or a typed number is confirmed |
| HSlider, VSlider | `VALUE_CHANGED` | `f32` | Each new value, also during a drag |
| HSlider, VSlider | `DRAG_STARTED` | `f32` | The handle or the track is pressed. The value is the one before |
| HSlider, VSlider | `DRAG_ENDED` | `f32` | Released, even if nothing changed |
| ItemList | `ITEM_SELECTED` | `usize` | Another row is selected |
| ItemList | `ITEM_ACTIVATED` | `usize` | Double click or Enter |
| VirtualList | several | | See [VirtualList](#virtuallist) |
| PopupMenu | `ITEM_SELECTED` | `usize` | A row is picked |
| GlView | `FAILED` | `String` | The content could not be set up. The user has no part in this one, nor in the next two |
| TextureRect | `LOADED` | `Vec2` | The picture from its `source` is there |
| TextureRect | `LOAD_FAILED` | `String` | It could not be loaded |
| HSplitContainer, VSplitContainer | `DRAGGED` | `f32` | Each move of the handle |
| TabContainer | `TAB_CHANGED` | `usize` | Another tab is opened |

All indexes start at 0.

### Pointer

`ui.is_pointer_over(node)` is true while the pointer is over a node or anything inside it, and `ui.on_pointer_over(node, |ui, over| ...)` runs when that changes. Both work for every node, including the ones the pointer passes through. A menu counts as part of the node that opened it.

### Look

`ui.set_look(node, look)` changes how a node and everything in it is shown, without a new layout. `ui.look(node)` returns the current one.

| Field | Default | Meaning |
| --- | --- | --- |
| `opacity` | `1.0` | At `0.0` the node also lets the pointer through |
| `offset` | `(0, 0)` | Moves it, in logical pixels |
| `scale` | `1.0` | Grows or shrinks it from its middle |

- `ui.tween(node, Tween::new(look, time))` gets there over time. `.ease(...)` takes `Ease::Linear`, `In`, `Out` (the default) or `InOut`, and `.then(|ui| ...)` runs something at the end.
- A new tween or `set_look` replaces the running tween, and its `then` does not run.
- `ui.rect(node)` is still the rectangle from the layout. Events and `cx.rect()` inside a widget match each other as always.
- A `GlView` keeps drawing at the size the layout gave it, and the finished picture is scaled.
- A fully transparent node can still get focus from the keyboard, so hide it as well.

### Keyboard

Tab and Shift+Tab move between input nodes and tab rows. Keys listed below work while the node has focus. `ui.focus(node)` moves focus from code.

`ui.shortcut(keys, |ui| ...)` runs something whatever has focus, and `ui.remove_shortcut(id)` takes it away again.

| Keys | Meaning |
| --- | --- |
| `Key::Space` | Just that key |
| `Mods::CTRL + Key::Char('f')` | With Ctrl. Letters are always lower case |
| `Mods::CTRL + Mods::SHIFT + Key::Char('z')` | With both |
| `Shortcut::new(Key::Right).repeats(true)` | Again and again while it is held |

- The focused widget gets a key first. Among shortcuts for the same key, the newest one wins.
- While the user types in a text field, only media keys, Escape, F keys and keys pressed with Ctrl or Alt count. While a menu or a dialog is open, only media keys do.
- Space runs its shortcut instead of something that was clicked with the mouse, but still presses a button reached with Tab.
- The media keys are `PlayPause`, `Stop`, `NextTrack`, `PreviousTrack`, `VolumeUp`, `VolumeDown` and `Mute`.

## Input

### Button

Runs something when clicked.

| Setting | Type | Default |
| --- | --- | --- |
| `text` | `String` | empty |
| `icon` | optional `Icon`, drawn before the text | `None` |

- **Create:** `Button::new("Save")`
- **Icon:** takes the colour of the text. An icon without a text makes the button square; give it a `tooltip` then. See [IconRect](#iconrect).
- **Signal:** `PRESSED`, when the mouse button is released over it.
- **Keys:** Enter or Space.
- **Variations:** `primary` for the main action, `flat` for a quiet one.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let save = ui.add(parent, Button::new("Save").variation("primary").tooltip("Write the file"));
    ui.connect(save, Button::PRESSED, move |ui, _| {
        ui[save].set_text("Saved");
        ui.set_disabled(save, true);
    });
}
```

### CheckBox

A box with a tick and a label. Good for options that take effect later, such as in a form.

| Setting | Type | Default |
| --- | --- | --- |
| `text` | `String` | empty |
| `on` | `bool` | `false` |

- **Create:** `CheckBox::new("Generate mipmaps")`
- **Signal:** `TOGGLED`, with the new value.
- **Keys:** Enter or Space. Clicking the label works too.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let advanced = ui.add(parent, CheckBox::new("Advanced").on(true));
    let extra = ui.add(parent, Label::new("More settings"));
    ui.connect(advanced, CheckBox::TOGGLED, move |ui, on| {
        if on { ui.show(extra) } else { ui.hide(extra) }
    });
}
```

### Switch

Exactly like [CheckBox](#checkbox), drawn as a sliding switch. Good for things that turn on right away.

- **Create:** `Switch::new("Wi-Fi")`
- **Signal:** `Switch::TOGGLED`

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let dark = ui.add(parent, Switch::new("Dark mode"));
    ui.connect(dark, Switch::TOGGLED, |ui, on| {
        let mode = if on { ColorMode::Dark } else { ColorMode::Light };
        ui.set_theme(Theme::ledger().mode(mode));
    });
}
```

### OptionButton

Shows the current choice and opens a menu with the others.

| Setting | Type | Default |
| --- | --- | --- |
| `items` | list of strings | empty |
| `selected` | optional `usize` | `None` |

- **Create:** `OptionButton::new(["Linear", "Nearest"])`. This selects the first item. In `scene!`, set `selected: 0` yourself.
- **Read:** `selected_text()` gives the chosen text as `Option<&str>`. `get_selected()` returns a reference: `*ui[node].get_selected()`.
- **Signal:** `ITEM_SELECTED`, with the index.
- **Keys:** Enter, Space, Up or Down open the menu. See [PopupMenu](#popupmenu) for the keys inside it.

`set_items` keeps the selected index as it is, so set `selected` again if the new list is different.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let size = ui.add(parent, OptionButton::new(["Small", "Medium", "Large"]).selected(1));
    ui.connect(size, OptionButton::ITEM_SELECTED, move |ui, i| {
        println!("{i}: {:?}", ui[size].selected_text());
    });
}
```

### LineEdit

One line of text.

| Setting | Type | Default |
| --- | --- | --- |
| `text` | `String` | empty |
| `placeholder` | `String`, shown while empty | empty |
| `read_only` | `bool`, can still be selected and copied | `false` |

- **Create:** `LineEdit::new("Untitled")`
- **Signals:** `TEXT_CHANGED` after every edit, `SUBMITTED` on Enter. Both carry the full text.
- **Also:** `select_all()`. Setting the text clears the undo history, and turns line breaks into spaces.
- **Keys:** the usual editing keys, with Ctrl+A, C, X, V, Z and Y. Ctrl+Shift+Z also redoes. Ctrl with an arrow, Backspace or Delete works a word at a time.
- **Mouse:** double click selects a word, triple click everything.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let task = ui.add(parent, LineEdit::default().placeholder("New task"));
    let tasks = ui.add(parent, VBoxContainer::new());
    ui.connect(task, LineEdit::SUBMITTED, move |ui, text| {
        ui.add(tasks, CheckBox::new(text));
        ui[task].set_text("");
    });
}
```

### TextEdit

Several lines of text, wrapped at its width, with a scroll bar when needed.

| Setting | Type | Default |
| --- | --- | --- |
| `text` | `String` | empty |
| `placeholder` | `String`, shown while empty | empty |
| `read_only` | `bool`, can still be selected and copied | `false` |

- **Create:** `TextEdit::new("First line\nSecond line")`
- **Signal:** `TEXT_CHANGED`, with the full text. There is no `SUBMITTED`, since Enter starts a new line.
- **Also:** setting the text clears the undo history and scrolls to the top.
- **Keys:** as in [LineEdit](#lineedit), plus Up, Down, Page Up and Page Down. Home and End go to the ends of the line, and with Ctrl to the ends of the text. Tab moves to the next node.
- **Mouse:** double click selects a word, triple click a line.

It asks for three lines of height, so give it `v_expand` or a `min_size`.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let notes = ui.add(parent, TextEdit::default().placeholder("Notes").v_expand(true));
    let count = ui.add(parent, Label::new("0 characters"));
    ui.connect(notes, TextEdit::TEXT_CHANGED, move |ui, text| {
        ui[count].set_text(format!("{} characters", text.chars().count()));
    });
}
```

### SpinBox

A number to type or step.

| Setting | Type | Default | Later |
| --- | --- | --- | --- |
| `value` | `f32` | `0.0` | `set_value`, `get_value` |
| `min`, `max` | `f32` | `0.0`, `100.0` | `set_limits(min, max)` |
| `step` | `f32`, `0.0` allows any value | `1.0` | only while building |

- **Create:** `SpinBox::new(min, max, value)`
- **Signal:** `VALUE_CHANGED`, when the user steps, or finishes typing with Enter or by leaving the field. It isn't sent while typing.
- **Keys:** Up and Down step, Enter confirms.
- **Mouse:** hold a button to keep stepping.

Values are kept within the limits and rounded to a step, counted from `min`. The step also decides how many decimals are shown. Text that isn't a number is replaced by the old value.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let width = ui.add(parent, SpinBox::new(0.0, 10.0, 2.5).step(0.5));
    ui.connect(width, SpinBox::VALUE_CHANGED, |_, v| println!("{v} m"));
}
```

### HSlider

A handle on a horizontal track, for picking a number by feel. It shows no number, so pair it with a label if the value matters.

| Setting | Type | Default | Later |
| --- | --- | --- | --- |
| `value` | `f32` | `0.0` | `set_value`, `get_value` |
| `min`, `max` | `f32` | `0.0`, `100.0` | `set_limits(min, max)` |
| `step` | `f32`, `0.0` allows any value | `1.0` | only while building |
| `secondary` | optional `(f32, f32)`, a fainter range such as the loaded part of a video | `None` | `set_secondary`, `get_secondary` |

- **Create:** `HSlider::new(min, max, value)`
- **Signals:** `VALUE_CHANGED`, for each new value during a drag. `DRAG_STARTED` and `DRAG_ENDED` around it, also for a plain click on the track. Keys only send `VALUE_CHANGED`.
- **Setting the value during a drag:** does nothing, so a position that keeps moving does not pull the handle away. `is_dragging()` tells whether there is one. What the user picked stays until you call `set_value` again.
- **Keys:** arrows move one step, Page Up and Page Down a tenth of the range, Home and End go to the limits.

For a range such as 0 to 1, set `step`. With the default of 1 there are only two positions.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let row = ui.add(parent, HBoxContainer::new());
    let volume = ui.add(row, HSlider::new(0.0, 1.0, 0.5).step(0.01).h_expand(true));
    let shown = ui.add(row, Label::new("50%"));
    ui.connect(volume, HSlider::VALUE_CHANGED, move |ui, v| {
        ui[shown].set_text(format!("{:.0}%", v * 100.0));
    });
}
```

### VSlider

[HSlider](#hslider) standing up, with the largest value at the top. Settings and keys are the same.

- **Create:** `VSlider::new(min, max, value)`
- **Signals:** `VSlider::VALUE_CHANGED`, `DRAG_STARTED` and `DRAG_ENDED`

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let bands = ui.add(parent, HBoxContainer::new());
    for hz in [60, 400, 2400] {
        let band = ui.add(bands, VSlider::new(-12.0, 12.0, 0.0).min_size((30.0, 160.0)));
        ui.connect(band, VSlider::VALUE_CHANGED, move |_, db| println!("{hz} Hz: {db} dB"));
    }
}
```

### ItemList

A scrolling list of text rows with one selected.

| Setting | Type | Default |
| --- | --- | --- |
| `items` | list of strings | empty |
| `selected` | optional `usize` | `None` |

- **Create:** `ItemList::new(["brick.png", "oak.png"])`. Nothing is selected at first.
- **Signals:** `ITEM_SELECTED` when another row is selected, `ITEM_ACTIVATED` on a double click or Enter. Both carry the index.
- **Keys:** Up, Down, Page Up, Page Down, Home and End move the selection.

`set_items` keeps the selected index if it still exists, even if another text is there now. `set_selected` scrolls the row into view. To add or remove one row, change your own list and call `set_items` again.

It asks for three rows of height, so give it `v_expand` or a `min_size`.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let files = ui.add(parent, ItemList::new(["brick.png", "oak.png"]).selected(0).v_expand(true));
    ui.connect(files, ItemList::ITEM_SELECTED, move |ui, i| println!("Show {}", ui[files].get_items()[i]));
    ui.connect(files, ItemList::ITEM_ACTIVATED, move |ui, i| println!("Open {}", ui[files].get_items()[i]));
}
```

### VirtualList

A list of any length whose rows you build yourself, from any nodes. Only the rows in sight exist, so ten thousand cost as little as ten.

| Setting | Type | Default |
| --- | --- | --- |
| `count` | `usize`, number of rows | `0` |
| `reorderable` | `bool`, the user can move rows | `false` |
| `draggable` | `bool`, rows can be dragged to other lists | `false` |
| `accepts_rows` | `bool`, takes rows of other lists | `false` |
| `accepts_files` | `bool`, rows that accept things also take files from other programs | `false` |

- **Create:** `VirtualList::new(height, |ui, i| ...)`. Every row has that height, and the closure returns the node for row `i`.
- **While building only:** `.on_built(|ui, row, i| ...)` runs with every new row, to connect the signals of what is in it (`set_on_built` does it later, if it needs the list's own handle). `.key(|ui, i| ...)` gives a `u64` that stays with a row wherever it goes. `.fixed(|ui, i| ...)` says which rows are headings. Those cannot be selected, dragged or activated. `.accepts_onto(|ui, i| ...)` says which rows take what is dropped onto them. `.drag_label(|ui, rows| ...)` gives a text that follows the pointer while rows are dragged (`set_drag_label` does it later).
- **Your data has changed:** call `set_count(n)` if there are more or fewer rows, `refresh()` if not, and `refresh_row(i)` for a single one.
- **Read and change:** `get_selected()`, `set_selected([1, 2])`, `is_selected(i)`, `get_current()` and `scroll_to_row(i)`.
- **Mouse:** click, Ctrl+click and Shift+click select. A click below the rows selects nothing.
- **Keys:** arrows, Page Up, Page Down, Home and End move. With Shift they select a range, and with Ctrl they leave the selection alone. Ctrl+Space selects one more row, Ctrl+A all of them. Alt+Up and Alt+Down move rows, if `reorderable`. Tab goes to the buttons of the current row only. Plain Space is left to you.

| Signal | Value | Sent when |
| --- | --- | --- |
| `SELECTION_CHANGED` | `()` | The user selects other rows |
| `ROW_ACTIVATED` | `usize` | Double click or Enter |
| `MENU_REQUESTED` | `RowMenu { row, pos }` | Right click, the menu key or Shift+F10 |
| `ROWS_MOVED` | `RowsMoved { rows, to }` | The user moves rows within the list |
| `ROWS_DROPPED` | `RowsDropped { from, rows, to }` | Rows of the list `from` are dropped here |
| `DROPPED_ONTO` | `DroppedOnto { what, row }` | Something is dropped onto a row |

```rust
use pleach::prelude::*;

struct Queue(Vec<(u64, String)>);

fn build(ui: &mut Ui, parent: NodeId) {
    ui.insert_state(Queue(vec![(7, "Paper Harbour".into()), (3, "Quiet Machines".into())]));
    let rows = VirtualList::new(40.0, |ui, i| {
        let title = ui.state::<Queue>().0[i].1.clone();
        scene! {
            HBoxContainer {
                Label { text: title, ellipsis: true, h_expand: true }
                Button { name: "Play", text: "Play" }
            }
        }
    });
    let rows = rows.key(|ui, i| ui.state::<Queue>().0[i].0).on_built(|ui, row, i| {
        let play: Handle<Button> = ui.get(row, "Play");
        ui.connect(play, Button::PRESSED, move |_, _| println!("Play song {i}"));
    });
    let list = ui.add(parent, rows.count(2).reorderable(true).v_expand(true));
    ui.connect(list, VirtualList::ROWS_MOVED, move |ui, moved| {
        moved.apply(&mut ui.state_mut::<Queue>().0);
        ui[list].refresh();
    });
}
```

The list never changes your data. `ROWS_MOVED` and `ROWS_DROPPED` only say what the user wants, and `to` is the row they should go in front of, counted before anything moves.

A row is built when it comes into sight and removed when it leaves, so anything that should last belongs in your data. One that has focus, or that the mouse holds, stays. With a `key`, the selection and the scroll position follow their rows through a refresh. Without it they go by index.

While rows are dragged, a line shows where they will land, the list scrolls near its edges, and Escape calls it off.

#### Dropping onto rows

With `accepts_onto`, things can be dropped onto a row instead of between two, such as songs onto a playlist. The row under the pointer lights up. It takes rows of other lists that are `draggable`, and any node you made draggable with `ui.set_draggable(node, label, value)`. The label is shown at the pointer, and the value arrives with the signal. `ui.clear_draggable(node)` ends it.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let names = ["Morning", "Long drives"];
    let playlists = VirtualList::new(36.0, move |_, i| Label::new(names[i]));
    let playlists = ui.add(parent, playlists.count(2).accepts_onto(|_, _| true));
    let card = ui.add(parent, Label::new("Paper Harbour"));
    ui.set_draggable(card, "Paper Harbour", 7_u64);
    ui.connect(playlists, VirtualList::DROPPED_ONTO, |_, d| match &d.what {
        Dragged::Rows { rows, .. } => println!("Songs {rows:?} to playlist {}", d.row),
        Dragged::Node { .. } => println!("Song {:?} to playlist {}", d.what.value::<u64>(), d.row),
        Dragged::Files(files) => println!("Files {files:?} to playlist {}", d.row),
    });
}
```

With `accepts_files(true)`, those rows also take files that are dragged in from another program, as `Dragged::Files`. Files dropped anywhere else go to `ui.on_file_drop` as before. This works on X11 only: elsewhere the place is not known, and all files go to `ui.on_file_drop`.

A list can have this and `reorderable` at once, because its own rows never land on each other. If it also has `accepts_rows`, the middle of a row means onto it and the edges mean next to it. Buttons and sliders inside a draggable node keep their own use of the mouse.

It draws no background, so put it in a [PanelContainer](#panelcontainer) if you want one. Labels that may be too long need `ellipsis`. It asks for three rows of height at most, so give it `v_expand` or a `min_size`.

The list can also be a popup itself, for example suggestions with `ui.attach_popup`. Then it gets the arrow keys and Enter while the user types, and a single click activates a row.

### PopupMenu

A menu that floats above everything else. Open it with `ui.open_popup` or `ui.attach_popup` instead of adding it to the tree.

| Setting | Type | Default |
| --- | --- | --- |
| `current` | optional `usize`, highlighted when it opens | `None` |

- **Create:** `PopupMenu::new(["Rename", "Delete"])`. `ui[menu].set_items(...)` replaces all rows and keeps the highlighted one if there is still a row with that text. `ui[menu].get_items()` returns them.
- **Signal:** `ITEM_SELECTED`, with the index. The menu then closes and is removed, so connect again each time you open one.
- **Keys:** arrows, Page Up, Page Down, Home and End move, Enter or Space picks, Escape closes.

`open_popup` takes the node that owns the menu, the rectangle to open next to, and the menu. A click outside closes it, and so does removing the owner. Other nodes can be popups too, for example a `PanelContainer` with a small form. Close those with `ui.close_popup(popup)`.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let more = ui.add(parent, Button::new("More"));
    ui.connect(more, Button::PRESSED, move |ui, _| {
        let menu = ui.open_popup(more, ui.rect(more), PopupMenu::new(["Rename", "Delete"]));
        ui.connect(menu, PopupMenu::ITEM_SELECTED, |_, i| match i {
            0 => println!("Rename"),
            _ => println!("Delete"),
        });
    });
}
```

`ui.attach_popup(owner, node)` opens a popup right under its owner and leaves focus where it is, which suits suggestions under a text field. Typing goes on, and the rest of the window can still be used.

- **Keys:** Up, Down, Page Up, Page Down, Enter and Escape go to the popup first, and on to the field if the popup does not use them. So Enter still submits the field while no row is highlighted.
- **Closing:** Escape, a click elsewhere or focus moving away close it. That click also does its normal job. Attaching something else to the same owner replaces it.
- **Other nodes:** any widget can be attached. It decides what its keys do and stays open when it is clicked.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let search = ui.add(parent, LineEdit::new("").placeholder("Search"));
    ui.connect(search, LineEdit::TEXT_CHANGED, move |ui, text| {
        let names = ["Apple", "Apricot", "Banana"];
        let found: Vec<_> = names.into_iter().filter(|n| n.to_lowercase().starts_with(&text)).collect();
        if text.is_empty() || found.is_empty() {
            return ui.close_popups();
        }
        let menu = ui.attach_popup(search, PopupMenu::new(found.clone()));
        ui.connect(menu, PopupMenu::ITEM_SELECTED, move |ui, i| ui[search].set_text(found[i]));
    });
}
```

### Dialogs

`ui.open_dialog(node)` opens any node in the middle of the window, as large as its content needs. Everything behind it is dimmed and gets no mouse or keys until the dialog closes.

- **Closing:** `ui.close_dialog(dialog)` or Escape. A click beside it does nothing. `ui.close_popups()` leaves dialogs open, and `ui.has_dialog()` tells whether there is one.
- **Focus:** goes to the first widget inside, unless you call `ui.focus` for another one. Tab stays inside. Afterwards focus goes back to where it was.
- **Shortcuts:** of those made with `ui.shortcut`, only media keys run.
- **Several:** a dialog can open another one on top. Menus that are open close first.

```rust
use pleach::prelude::*;

fn ask(ui: &mut Ui) {
    let dialog = ui.open_dialog(scene! {
        PanelContainer {
            VBoxContainer {
                Label { text: "Delete this playlist?", variation: "heading" }
                HBoxContainer {
                    Button { name: "Keep", text: "Keep" }
                    Button { name: "Delete", text: "Delete", variation: "primary" }
                }
            }
        }
    });
    let (keep, delete): (Handle<Button>, Handle<Button>) = (ui.get(dialog, "Keep"), ui.get(dialog, "Delete"));
    ui.connect(keep, Button::PRESSED, move |ui, _| ui.close_dialog(dialog));
    ui.connect(delete, Button::PRESSED, move |ui, _| {
        ui.close_dialog(dialog);
        println!("Deleted");
    });
}
```

## Display

These show something and, except for [GlView](#glview), send no signals. The pointer passes through them.

### Label

Text the user can't edit or select.

| Setting | Type | Default |
| --- | --- | --- |
| `text` | `String`, may contain line breaks | empty |
| `autowrap` | `bool`, breaks long text into lines | `false` |
| `ellipsis` | `bool`, lets the label get narrower than its text, which then ends in "…" | `false` |
| `align` | `Align`, where each line sits | `Align::Fill`, same as `Start` |

- **Create:** `Label::new("Ready")`
- **Ellipsis:** set `h_expand` as well, so the label takes the room there is. Buttons, lists and tabs shorten text by themselves.
- **Variations:** `heading` is larger and bold, `muted` is quieter.

Without `autowrap`, a label is always as wide as its text, and so is the window around it. Turn it on for sentences. `align` moves the text inside the label, while `h` moves the label inside its slot.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    ui.add(parent, Label::new("Import textures").variation("heading"));
    ui.add(parent, Label::new("Large files are scaled down to fit the limit below.").autowrap(true).variation("muted"));
}
```

### ProgressBar

Shows how far something has come.

| Setting | Type | Default |
| --- | --- | --- |
| `value` | `f32` | `0.0` |
| `max` | `f32` | `100.0` |

- **Create:** `ProgressBar::new(value, max)`

The bar starts at 0 and stays within its frame if `value` is out of range. It shows no number.

```rust
use std::time::Duration;
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let bar = ui.add(parent, ProgressBar::new(0.0, 20.0));
    ui.every(Duration::from_millis(100), move |ui| {
        let done = ui[bar].get_value() + 1.0;
        ui[bar].set_value(done);
        done < 20.0
    });
}
```

### TextureRect

Shows a picture.

| Setting | Type | Default |
| --- | --- | --- |
| `texture` | optional `Texture` | `None` |
| `source` | optional `ImageSource`, takes the place of `texture` | `None` |
| `fit` | `ImageFit` | `ImageFit::Cover` |
| `radius` | `f32`, how round the corners are | `0.0` |
| `material` | optional `Material`, a shader that changes the picture | none |

- **Create:** `TextureRect::new(texture)`, or `TextureRect::from_source(source)` to load in the background.
- **Make a texture:** `Texture::load(path)`, `Texture::from_png(bytes)` or `Texture::from_rgba(width, height, bytes)`. Files can be PNG, JPEG or WebP. Add `.pixelated()` to keep pixel art sharp.
- **Signals:** `LOADED` with the size in the file, and `LOAD_FAILED` with the reason. Only a `source` sends them.

| `ImageFit` | Result |
| --- | --- |
| `Cover` | Fills the rectangle and cuts off what sticks out |
| `Contain` | Shows the whole picture, with space around it |
| `Stretch` | Fills the rectangle and distorts the picture |

It asks for no room by itself, so **without a `min_size` or `expand` it can be invisible**.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) -> pleach::Result {
    let picture = Texture::load("icon.png")?.pixelated();
    ui.add(parent, TextureRect::new(picture).fit(ImageFit::Contain).min_size((128.0, 128.0)));
    Ok(())
}
```

`Texture::load` holds up the window until it is done, which is fine for a few small files. For covers, photos and anything in a long list, give the node an `ImageSource`:

| Source | The file comes from |
| --- | --- |
| `ImageSource::file(path)` | A file |
| `ImageSource::bytes(key, data)` | Memory |
| `ImageSource::read(key, code)` | Your own code, which runs on another thread |

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let cover = ImageSource::file("cover.jpg");
    let art = ui.add(parent, TextureRect::from_source(cover.clone()).radius(8.0).min_size((160.0, 160.0)));
    ui.connect(art, TextureRect::LOAD_FAILED, |_, why| println!("No cover: {why}"));
    let again = ui.add(parent, Button::new("It has changed"));
    ui.connect(again, Button::PRESSED, move |ui, _| ui.forget_image(&cover));
}
```

The picture is loaded when the node is first seen, shrunk to about the size it is shown at, and faded in. What is on screen comes first, and what has been scrolled away in the meantime is skipped. Sources with the same path or key share one picture, which is there at once the next time. Pictures that nothing shows stay in memory up to 64 MB, or what `ui.set_image_memory(bytes)` says.

For your own drawing, `ui.load_texture(&source, max_size, |ui, result| ...)` loads a `Texture` in the background.

### GlView

Shows what your own OpenGL code draws, such as a video or a 3D scene.

- **Create:** `GlView::new(content)`, where `content` implements `GlContent`
- **New frame:** `ui.redraw_view(view)` draws the window again without a new layout. From another thread, send it through `ui.remote()`.
- **Signal:** `FAILED` with a message if `setup` returns an error. The view then stays empty.

| `GlContent` | Runs |
| --- | --- |
| `setup(&mut self, gl: &GlLoader)` | Once, before the first frame. `gl.get_proc_address` finds OpenGL functions |
| `draw(&mut self, target: &GlTarget)` | While the view is visible, after `redraw_view` and for each new size |
| `presented(&mut self)` | After the window has shown a new frame. Optional |
| `cleanup(&mut self)` | Once, when the node is removed or the window closes, before your `ui.insert_state` data is dropped. Optional |

The context is OpenGL 3.3 core or later. It is current in all four, with its state at the defaults, and Pleach resets what it needs afterwards. Don't keep the framebuffer in `target`, since it changes with the size.

`setup` runs when the view is first drawn, not in `ui.add`, so a view that starts hidden isn't set up yet. If something has to wait for it, such as loading a video, start that from `setup` itself, through a `Remote` if it needs the `Ui`.

`target.width` and `target.height` are physical pixels, zoom included. Fill all of it: the view is always opaque, whatever alpha you write. Rows start at the bottom, as in a window. There is no depth buffer, so a 3D scene needs a framebuffer of its own.

The content is drawn into a texture. Other nodes can lie on top, containers can clip it, and moving the pointer over a button does not draw it again. Hiding, resizing or moving the view, also with `ui.reparent`, never sets it up a second time. A hidden view gets no calls to `draw`.

Like [TextureRect](#texturerect), it needs a `min_size` or `expand` to be seen. It can't be written inside `scene!`, because it always needs content. To react to clicks, put it inside a widget of your own.

```rust
use std::{thread, time::Duration};
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId, scene: impl GlContent) {
    let view = ui.add(parent, GlView::new(scene).v_expand(true));
    ui.connect(view, GlView::FAILED, |_, message| eprintln!("{message}"));

    let remote = ui.remote();
    thread::spawn(move || {
        while remote.run(move |ui| ui.redraw_view(view)) {
            thread::sleep(Duration::from_millis(40));
        }
    });
}
```

`cargo run --example glview` is a complete program.

### IconRect

A shape in one colour, such as a play sign.

| Setting | Type | Default |
| --- | --- | --- |
| `icon` | optional `Icon` | `None` |

- **Create:** `IconRect::new(icon)`
- **Icon:** `Icon::path(d, size)` takes an SVG path, the text in `<path d="...">`, and the size of its `viewBox`. Only that one path: no colours, strokes or whole SVG files.
- **Size:** fits next to text. Set `min_size` for a larger one.
- **Colour:** that of the text around it. Change it with `style.text` or the `muted` variation.

```rust
use pleach::prelude::*;

const PLAY: Icon = Icon::path("M8 5v14l11-7z", 24.0);
const PAUSE: Icon = Icon::path("M6 5h4v14h-4z M14 5h4v14h-4z", 24.0);

fn build(ui: &mut Ui, parent: NodeId) {
    ui.add(parent, IconRect::new(PLAY).min_size((48.0, 48.0)));
    let play = ui.add(parent, Button::new("").icon(PLAY).tooltip("Play or pause"));
    ui.connect(play, Button::PRESSED, move |ui, _| {
        let next = if ui[play].get_icon() == Some(PLAY) { PAUSE } else { PLAY };
        ui[play].set_icon(next);
    });
}
```

### ColorRect

A plain block of colour.

| Setting | Type | Default |
| --- | --- | --- |
| `color` | `Color` | transparent |

- **Create:** `ColorRect::new(Color::hex(0xe93939))`. `Color::rgb` and `Color::rgba` work too.

Like [TextureRect](#texturerect), it needs a `min_size` or `expand` to be seen.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let swatch = ui.add(parent, ColorRect::new(Color::rgb(40, 120, 90)).min_size((48.0, 48.0)));
    let red = ui.add(parent, Button::new("Red"));
    ui.connect(red, Button::PRESSED, move |ui, _| ui[swatch].set_color(Color::hex(0xe93939)));
}
```

### HSeparator

A horizontal line between things stacked in a [VBoxContainer](#vboxcontainer). It has no settings of its own.

- **Create:** `HSeparator::default()`, or `HSeparator {}` in `scene!`.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    ui.add(parent, scene! {
        VBoxContainer {
            Label { text: "Account" }
            HSeparator {}
            Label { text: "Appearance" }
        }
    });
}
```

### VSeparator

A vertical line between things in an [HBoxContainer](#hboxcontainer). It has no settings of its own.

- **Create:** `VSeparator::default()`, or `VSeparator {}` in `scene!`.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    ui.add(parent, scene! {
        HBoxContainer {
            Button { text: "Undo", variation: "flat" }
            VSeparator {}
            Button { text: "Export", variation: "flat" }
        }
    });
}
```

## Containers

A container decides where its children go. Children say how they want to sit with `h`, `v`, `h_expand` and `v_expand`.

### Control

A plain node whose children sit where their `anchor` says. Use it for overlays, such as a game's interface, or empty as a spacer. It has no settings of its own.

- **Create:** `Control`

Children can overlap, and later ones are in front. A `Control` doesn't grow to fit them, so let it expand or give it a `min_size`.

| Anchors | Place |
| --- | --- |
| `TopLeft`, `CenterTop`, `TopRight` | Along the top |
| `CenterLeft`, `Center`, `CenterRight` | Along the middle |
| `BottomLeft`, `CenterBottom`, `BottomRight` | Along the bottom |
| `TopWide`, `HCenterWide`, `BottomWide` | Full width, at the top, middle or bottom |
| `LeftWide`, `VCenterWide`, `RightWide` | Full height, at the left, middle or right |
| `FullRect` | Everywhere |

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let overlay = ui.add(parent, Control.h_expand(true).v_expand(true));
    ui.add(overlay, Label::new("Score: 0").anchor(Anchor::TopRight, 16.0));
    ui.add(overlay, Button::new("Pause").anchor(Anchor::BottomLeft, 16.0));

    // As a spacer: pushes "Help" to the right.
    let bar = ui.add(parent, HBoxContainer::new());
    ui.add(bar, Button::new("File"));
    ui.add(bar, Control.h_expand(true));
    ui.add(bar, Button::new("Help"));
}
```

### HBoxContainer

Children side by side.

| Setting | Type | Default |
| --- | --- | --- |
| `gap` | optional `f32`, space between children | from the theme |
| `align` | `Align`, where the children gather when none expands | `Align::Fill`, same as `Start` |

- **Create:** `HBoxContainer::new()`

Children are as wide as they need to be, and those with `h_expand` share the rest. They fill the height unless you set `v`.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    ui.add(parent, scene! {
        HBoxContainer {
            align: Align::End,
            Button { name: "Cancel", text: "Cancel" }
            Button { name: "Save", text: "Save", variation: "primary" }
        }
    });
}
```

### VBoxContainer

Children stacked from top to bottom. It has the same settings as [HBoxContainer](#hboxcontainer), but here `v_expand` shares out the room and children fill the width.

- **Create:** `VBoxContainer::new()`

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let column = ui.add(parent, VBoxContainer::new().gap(4.0));
    ui.add(column, Label::new("Notes"));
    ui.add(column, TextEdit::new("").v_expand(true));
    ui.add(column, Button::new("Save").h(Align::End));
}
```

### GridContainer

Children in rows of a fixed length, filled from left to right.

| Setting | Type | Default |
| --- | --- | --- |
| `columns` | `usize` | `1` |
| `gap` | optional `f32`, space between cells | from the theme |

- **Create:** `GridContainer::new(2)`

Each column is as wide as its widest child. If one child expands, its whole column or row does. Hidden children are skipped, so the ones after them move up. Use an empty [Control](#control) to leave a cell blank.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    ui.add(parent, scene! {
        GridContainer {
            columns: 2,
            Label { text: "Name" }
            LineEdit { name: "Name", h_expand: true }
            Label { text: "Size" }
            SpinBox { name: "Size", max: 4096.0, value: 1024.0 }
        }
    });
}
```

### FlowContainer

Children side by side, starting a new row whenever the next one doesn't fit.

| Setting | Type | Default |
| --- | --- | --- |
| `even` | `bool`, makes all children equally wide, so that they fill the row | `false` |
| `gap` | optional `f32`, space between children and between rows | from the theme |

- **Create:** `FlowContainer::new()` for tags, `FlowContainer::new().even(true)` for cards.

With `even`, the children are at least as wide as the widest one needs, so a `min_size` on the cards decides how many fit. In a row that is not full they keep the same width. It creates every child, so it suits some hundreds of them at most.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let page = ui.add(parent, ScrollContainer::new().v_expand(true));
    let cards = ui.add(page, FlowContainer::new().even(true).v(Align::Start));
    for i in 1..=30 {
        let card = ui.add(cards, PanelContainer::new().min_size((150.0, 0.0)));
        ui.add(card, Label::new(format!("Album {i}")).ellipsis(true));
    }
}
```

### MarginContainer

Keeps the same space on all four sides of its child.

| Setting | Type | Default |
| --- | --- | --- |
| `margin` | `f32` | `12.0` |

- **Create:** `MarginContainer::new(16.0)`

The window has no margin of its own, so this is often the first node you add. Give it one child. Several would lie on top of each other.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui) {
    let root = ui.root();
    let margin = ui.add(root, MarginContainer::new(16.0));
    ui.add(margin, VBoxContainer::new());
}
```

### PanelContainer

Draws a raised surface behind its child.

| Setting | Type | Default |
| --- | --- | --- |
| `padding` | optional `f32`, space inside the edge | from the theme |

- **Create:** `PanelContainer::new()`

Give it one child. Unlike most containers, it stops the pointer, so a click on a panel doesn't reach what's behind it.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let panel = ui.add(parent, PanelContainer::new().padding(20.0));
    ui.add(panel, Label::new("Nothing selected"));
}
```

### CenterContainer

Keeps its child at its smallest size, in the middle. It has no settings of its own.

- **Create:** `CenterContainer`

The child's `h`, `v` and `expand` settings have no effect here. Use `min_size` to make it larger.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let center = ui.add(parent, CenterContainer.v_expand(true));
    ui.add(center, Button::new("Open a project"));
}
```

### HSplitContainer

Two children side by side, with a handle between them to drag.

| Setting | Type | Default |
| --- | --- | --- |
| `split` | `f32`, width of the first child | `0.0`, as small as it can be |

- **Create:** `HSplitContainer::new(220.0)`
- **Signal:** `DRAGGED`, with the position of the handle during a drag. It can be past what the children allow. Once the user lets go, `get_split()` is the real width.

Both children always keep their smallest size. When the window grows, the second child gets the extra room. Add exactly two children, since any more are not shown.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let split = ui.add(parent, HSplitContainer::new(220.0).v_expand(true));
    ui.add(split, ItemList::new(["One", "Two"]));
    ui.add(split, TextEdit::new(""));
}
```

### VSplitContainer

[HSplitContainer](#hsplitcontainer) with one child above the other. `split` is the height of the top one.

- **Create:** `VSplitContainer::new(300.0)`
- **Signal:** `VSplitContainer::DRAGGED`

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let split = ui.add(parent, VSplitContainer::new(300.0).v_expand(true));
    ui.add(split, TextEdit::new("The document"));
    ui.add(split, ItemList::new(["Messages go here"]));
}
```

### ScrollContainer

Lets its child be larger than itself and scrolls it.

| Setting | Type | Default |
| --- | --- | --- |
| `vertical` | `bool`, scrolls up and down | `true` |
| `horizontal` | `bool`, scrolls sideways | `false` |

- **Create:** `ScrollContainer::new()`, or `ScrollContainer::new().horizontal(true).vertical(false)` for a strip of cards.
- **Read:** `offset()` is the distance from the top, in pixels, and `offset_x()` the one from the left.
- **Sideways:** use Shift and the wheel, a touchpad or the bar. A strip that only goes sideways leaves the plain wheel to the page around it.
- **Scroll from code:** `scroll_to(offset)`, `scroll_to_x(offset)`, or `ui.reveal(node)` to bring something inside it into view.

In a direction that scrolls it only asks for 40 pixels, so give it `v_expand` or a `min_size`. In the other one it is as large as its child needs. Put several things in a [VBoxContainer](#vboxcontainer) first, since it takes one child.

[ItemList](#itemlist) and [TextEdit](#textedit) scroll by themselves and don't need one.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let scroll = ui.add(parent, ScrollContainer::new().v_expand(true));
    let rows = ui.add(scroll, VBoxContainer::new());
    for i in 1..=50 {
        ui.add(rows, CheckBox::new(format!("Item {i}")));
    }
    let top = ui.add(parent, Button::new("Back to the top"));
    ui.connect(top, Button::PRESSED, move |ui, _| ui[scroll].scroll_to(0.0));
}
```

### TabContainer

Shows one child at a time, with a row of tabs to pick from. Each tab's title is its child's `name`.

| Setting | Type | Default |
| --- | --- | --- |
| `current` | `usize` | `0` |

- **Create:** `TabContainer::new()`
- **Signal:** `TAB_CHANGED`, with the index of the new tab.
- **Keys:** Left and Right, while the tab row has focus.

Hiding a child hides its tab as well, and the index only counts visible children. The container is sized for the open tab, so give it a `min_size` if the window shouldn't grow when switching.

```rust
use pleach::prelude::*;

fn build(ui: &mut Ui, parent: NodeId) {
    let tabs = ui.add(parent, TabContainer::new().v_expand(true));
    ui.add(tabs, TextEdit::new("").name("Notes"));
    ui.add(tabs, ItemList::new(["One", "Two"]).name("History"));
    ui.connect(tabs, TabContainer::TAB_CHANGED, |_, i| println!("Tab {i}"));
}
```
