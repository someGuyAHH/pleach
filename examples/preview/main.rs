//! One page for every node, each with something to do. A log shows the signals as they are sent.

use std::{any::type_name, collections::VecDeque, fmt::Debug};

use pleach::prelude::*;

#[path = "../shared/art.rs"]
mod art;
mod containers;
mod display;
mod inputs;
mod styles;
#[path = "../shared/waves.rs"]
mod waves;

pub struct Page {
    /// The type of the node it shows, and the name of the page's own node.
    pub name: &'static str,
    about: &'static str,
    build: fn(&mut Ui, NodeId),
}

#[rustfmt::skip]
pub const PAGES: [Page; 34] = [
    Page { name: "Button", build: inputs::button, about: "Earn coins, then hire helpers to earn them for you. The second button is disabled until you can afford it." },
    Page { name: "CheckBox", build: inputs::check_box, about: "Tick things off. The box at the top ticks them all, and follows along when you do it one by one." },
    Page { name: "Switch", build: inputs::switch, about: "Each switch lights a lamp. The main switch disables the whole group at once." },
    Page { name: "OptionButton", build: inputs::option_button, about: "Pick two units to convert between. With the menu open, the arrow keys work too." },
    Page { name: "LineEdit", build: inputs::line_edit, about: "Guess a number from 1 to 100 and press Enter. The line below reacts to every letter you type." },
    Page { name: "TextEdit", build: inputs::text_edit, about: "Counts as you type. Undo, redo and the clipboard work with the usual shortcuts." },
    Page { name: "SpinBox", build: inputs::spin_box, about: "Set up the dice and roll them. Hold a button to keep stepping, or type a number." },
    Page { name: "HSlider", build: inputs::h_slider, about: "Two sliders that move each other. Setting a value from code sends no signal, so they never loop. Drag the third one while it plays: it waits for you." },
    Page { name: "VSlider", build: inputs::v_slider, about: "An equaliser. Pick a preset, or move the bands together." },
    Page { name: "ItemList", build: inputs::item_list, about: "A to-do list. Double-click a row or press Enter to mark it as done." },
    Page { name: "VirtualList", build: inputs::virtual_list, about: "Ten thousand songs, of which only the ones in sight exist. Drag some to the queue or onto a playlist, and change the order of the queue with the mouse or Alt+Up and Alt+Down." },
    Page { name: "PopupMenu", build: inputs::popup_menu, about: "Every row opens its own menu, and the choice acts on that row. Removing one asks first, in a dialog." },
    Page { name: "Label", build: display::label, about: "Type the text and change how it is shown." },
    Page { name: "ProgressBar", build: display::progress_bar, about: "A pretend download, driven by a timer. Change its speed while it runs." },
    Page { name: "TextureRect", build: display::texture_rect, about: "Resize the frame to see how each fit treats the picture." },
    Page { name: "GlView", build: display::gl_view, about: "A small sea, drawn by this example's own OpenGL code. Each new frame redraws the window without a new layout." },
    Page { name: "IconRect", build: display::icon_rect, about: "Shapes that take the colour of the text and stay sharp at every size. The buttons use them too." },
    Page { name: "ColorRect", build: display::color_rect, about: "Mix a colour with the sliders, or type a code such as 2f4fc0 and press Enter." },
    Page { name: "HSeparator", build: display::h_separator, about: "A journal. Each new line gets a separator above it." },
    Page { name: "VSeparator", build: display::v_separator, about: "Separators divide this toolbar into groups. The buttons change the text below." },
    Page { name: "Control", build: containers::control, about: "Places its children by their anchors. Press the button inside to send it to the next one." },
    Page { name: "HBoxContainer", build: containers::boxes::<false>, about: "Children side by side. Press one to let it take the spare room." },
    Page { name: "VBoxContainer", build: containers::boxes::<true>, about: "Children stacked up. Press one to let it take the spare room." },
    Page { name: "GridContainer", build: containers::grid, about: "Lights Out. A press flips a cell and its neighbours. Turn every light off." },
    Page { name: "FlowContainer", build: containers::flow, about: "Cards that wrap. Drag the window narrower, or change how wide a card has to be." },
    Page { name: "MarginContainer", build: containers::margin, about: "Keeps space around what is inside it." },
    Page { name: "PanelContainer", build: containers::panel, about: "Draws a surface behind what is inside it, like these notes." },
    Page { name: "CenterContainer", build: containers::center, about: "Keeps what is inside it in the middle, whatever its size." },
    Page { name: "HSplitContainer", build: containers::splits::<false>, about: "Drag the handle between the two sides." },
    Page { name: "VSplitContainer", build: containers::splits::<true>, about: "Drag the handle between the two halves." },
    Page { name: "ScrollContainer", build: containers::scroll, about: "Holds more than fits. Use the wheel, the bar or the buttons, or press Tab to walk through the rows. The strip below goes sideways: use Shift and the wheel." },
    Page { name: "TabContainer", build: containers::tabs, about: "Order a pizza. The buttons below move between the same tabs." },
    Page { name: "Themes", build: styles::themes, about: "A theme written as text. Change it and watch the other side." },
    Page { name: "Shaders", build: styles::shaders, about: "The shader below paints the banner. Change its code while it runs. If it has a mistake, the last one that worked goes on." },
];

/// The parts of the window that stay when the page changes.
#[derive(Clone, Copy)]
struct Shell {
    nodes: Handle<ItemList>,
    stage: Handle<ScrollContainer>,
    log: Handle<Label>,
}

/// The newest signals first, with repeats counted instead of listed.
#[derive(Default)]
struct Log(VecDeque<(String, String, usize)>);

const SILENCE: &str = "Use something above. The signals it sends show up here.";

pub fn build(ui: &mut Ui) {
    let root = ui.root();
    let scene = ui.add(
        root,
        scene! {
            HSplitContainer {
                split: 210.0,
                MarginContainer {
                    VBoxContainer {
                        LineEdit { name: "Filter", placeholder: "Find a node" }
                        ItemList { name: "Nodes", items: PAGES.iter().map(|p| p.name), v_expand: true }
                        OptionButton { name: "Look", items: ["Ledger", "Petrol", "Brick", "Pebble", "Ember"], selected: 0 }
                        OptionButton { name: "Mode", items: ["Follow system", "Light", "Dark"], selected: 0 }
                    }
                }
                MarginContainer {
                    VSplitContainer {
                        split: 480.0,
                        ScrollContainer { name: "Stage", min_size: (0, 160) }
                        PanelContainer {
                            VBoxContainer {
                                HBoxContainer {
                                    Label { text: "Signals", h_expand: true }
                                    Button { name: "Clear", text: "Clear", variation: "flat" }
                                }
                                ScrollContainer {
                                    v_expand: true,
                                    VBoxContainer { Label { name: "Log", text: SILENCE, variation: "muted" } }
                                }
                            }
                        }
                    }
                }
            }
        },
    );
    let shell = Shell { nodes: ui.get(scene, "Nodes"), stage: ui.get(scene, "Stage"), log: ui.get(scene, "Log") };
    ui.insert_state(shell);
    ui.insert_state(Log::default());
    open(ui, PAGES[0].name);

    // These three belong to the preview itself, so they are connected without the log.
    let filter: Handle<LineEdit> = ui.get(scene, "Filter");
    ui.connect(filter, LineEdit::TEXT_CHANGED, move |ui, text| {
        let wanted = text.to_lowercase();
        let found = PAGES.iter().map(|p| p.name).filter(|n| n.to_lowercase().contains(&wanted));
        let current = ui[shell.nodes].get_selected().map(|i| ui[shell.nodes].get_items()[i].clone());
        ui[shell.nodes].set_items(found);
        let row = ui[shell.nodes].get_items().iter().position(|n| Some(n) == current.as_ref());
        ui[shell.nodes].set_selected(row);
    });
    ui.connect(shell.nodes, ItemList::ITEM_SELECTED, move |ui, i| {
        let name = ui[shell.nodes].get_items()[i].clone();
        open(ui, &name);
    });
    let clear = ui.get(scene, "Clear");
    ui.connect(clear, Button::PRESSED, |ui, _| clear_log(ui));

    let (look, mode): (Handle<OptionButton>, Handle<OptionButton>) = (ui.get(scene, "Look"), ui.get(scene, "Mode"));
    for menu in [look, mode] {
        ui.connect(menu, OptionButton::ITEM_SELECTED, move |ui, _| {
            let theme = match ui[look].get_selected() {
                Some(1) => Theme::petrol(),
                Some(2) => Theme::brick(),
                Some(3) => Theme::pebble(),
                Some(4) => Theme::ember(),
                _ => Theme::ledger(),
            };
            ui.set_theme(theme.mode(match ui[mode].get_selected() {
                Some(1) => ColorMode::Light,
                Some(2) => ColorMode::Dark,
                _ => ColorMode::System,
            }));
        });
    }
}

/// Shows the page for a node and returns the page. Pages are built when first opened, and keep
/// what you did on them after that.
pub fn open(ui: &mut Ui, name: &str) -> NodeId {
    let shell = *ui.state::<Shell>();
    for page in ui.children(shell.stage).to_vec() {
        ui.hide(page);
    }
    let page = ui.children(shell.stage).iter().copied().find(|p| ui.props(*p).name == name);
    let page = page.unwrap_or_else(|| {
        let info = PAGES.iter().find(|p| p.name == name).expect("every row in the list has a page");
        let page = ui.add(
            shell.stage,
            scene! {
                VBoxContainer {
                    name: name,
                    Label { text: name, variation: "heading" }
                    Label { text: info.about, variation: "muted", autowrap: true }
                    Control { min_size: (0, 4) }
                }
            },
        );
        (info.build)(ui, page);
        page
    });
    ui.show(page);
    ui[shell.stage].scroll_to(0.0);
    let row = ui[shell.nodes].get_items().iter().position(|n| n == name);
    ui[shell.nodes].set_selected(row);
    clear_log(ui);
    page
}

/// Connects `f` to a signal, and writes the signal to the log whenever it is sent.
fn on<W: Widget, A: Clone + Debug + 'static>(
    ui: &mut Ui,
    from: Handle<W>,
    signal: Signal<W, A>,
    mut f: impl FnMut(&mut Ui, A) + 'static,
) {
    ui.connect(from, signal, move |ui, args| {
        let text = if size_of::<A>() == 0 { String::new() } else { format!("{args:?}") };
        write_log(ui, format!("{}.{}", short_name::<W>(), signal.name()), text);
        f(ui, args);
    });
}

/// `HSlider` rather than `pleach::widgets::ranges::Slider<false>`.
fn short_name<W>() -> &'static str {
    match type_name::<W>().rsplit("::").next().unwrap_or_default() {
        "Slider<false>" => "HSlider",
        "Slider<true>" => "VSlider",
        "SplitContainer<false>" => "HSplitContainer",
        "SplitContainer<true>" => "VSplitContainer",
        "Toggle<false>" => "CheckBox",
        "Toggle<true>" => "Switch",
        other => other,
    }
}

fn write_log(ui: &mut Ui, signal: String, mut args: String) {
    if let Some((end, _)) = args.char_indices().nth(60) {
        args.truncate(end);
        args.push('…');
    }
    ui.with_state(|ui, log: &mut Log| {
        match log.0.front_mut() {
            Some(last) if last.0 == signal => *last = (signal, args, last.2 + 1),
            _ => log.0.push_front((signal, args, 1)),
        }
        log.0.truncate(100);
        let lines = log.0.iter().map(|(signal, args, times)| match times {
            1 => format!("{signal}({args})"),
            n => format!("{signal}({args})  × {n}"),
        });
        let label = ui.state::<Shell>().log;
        ui[label].set_text(lines.collect::<Vec<_>>().join("\n"));
    });
}

fn clear_log(ui: &mut Ui) {
    ui.state_mut::<Log>().0.clear();
    let label = ui.state::<Shell>().log;
    ui[label].set_text(SILENCE);
}

/// A number from 0 up to, but not including, `below`.
fn random(below: usize) -> usize {
    use std::hash::{BuildHasher, RandomState};
    RandomState::new().hash_one(below) as usize % below.max(1)
}

#[allow(dead_code)]
fn main() -> pleach::Result {
    App::new("Pleach preview").size(980, 700).run(build)
}
