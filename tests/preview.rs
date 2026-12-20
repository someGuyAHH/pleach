//! Uses every page of the preview example, and so every node, the way a person would.

use std::time::Duration;

use pleach::{prelude::*, testing::Harness};

#[path = "../examples/preview/main.rs"]
mod preview;

/// The preview in a window tall enough to show any page without scrolling.
fn window() -> Harness {
    let mut t = Harness::new(1100.0, 1500.0);
    preview::build(&mut t.ui);
    let root = t.ui.root();
    let shell: Vec<_> = descendants(&t.ui, root);
    let split = shell.into_iter().find_map(|n| t.ui.cast::<VSplitContainer>(n)).unwrap();
    t.ui[split].set_split(1200.0);
    t
}

fn page(name: &str) -> (Harness, NodeId) {
    let mut t = window();
    let p = preview::open(&mut t.ui, name);
    (t, p)
}

fn descendants(ui: &Ui, node: NodeId) -> Vec<NodeId> {
    let mut all = vec![node];
    all.extend(ui.children(node).iter().flat_map(|c| descendants(ui, *c)));
    all
}

fn text(t: &Harness, p: NodeId, name: &str) -> String {
    let l: Handle<Label> = t.ui.get(p, name);
    t.ui[l].get_text().clone()
}

fn log(t: &Harness) -> String {
    text(t, t.ui.root(), "Log")
}

fn click(t: &mut Harness, p: NodeId, name: &str) {
    let n = t.ui.find(p, name).unwrap_or_else(|| panic!("no node named {name}"));
    t.click(n);
}

/// Opens an option button and picks a row with the keyboard.
fn choose(t: &mut Harness, p: NodeId, name: &str, row: usize) {
    click(t, p, name);
    t.key(Key::Home);
    (0..row).for_each(|_| t.key(Key::Down));
    t.key(Key::Enter);
}

/// Drags a slider all the way to the right or the top.
fn slide_to_end(t: &mut Harness, p: NodeId, name: &str) {
    let n = t.ui.find(p, name).unwrap();
    let r = t.rect(n);
    t.drag(r.center(), vec2(r.right() + 50.0, r.y - 50.0));
}

#[test]
fn every_node_in_the_library_has_a_page() {
    let exports = include_str!("../src/widgets/mod.rs");
    let exports = exports.lines().skip_while(|l| !l.starts_with("pub use")).take_while(|l| !l.is_empty());
    let exports = exports.filter(|l| !l.starts_with("pub(crate)")).collect::<String>();
    // Shared types behind the H and V versions, a setting, and what some signals carry.
    let not_nodes = ["BoxContainer", "SplitContainer", "Separator", "Slider", "ImageFit"];
    let not_nodes = [&not_nodes[..], &["Dragged", "DroppedOnto", "RowMenu", "RowsDropped", "RowsMoved"]].concat();
    let nodes: Vec<_> = exports
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.starts_with(char::is_uppercase) && !not_nodes.contains(w))
        .collect();
    // Two pages are about looks instead.
    assert_eq!(nodes.len() + 2, preview::PAGES.len());
    for n in nodes {
        assert!(preview::PAGES.iter().any(|p| p.name == n), "{n} has no page");
    }
}

#[test]
fn every_page_sends_signals_and_survives_being_poked() {
    for info in &preview::PAGES {
        let (mut t, p) = page(info.name);
        let mut sent = String::new();
        for node in descendants(&t.ui, p) {
            t.ui.layout();
            if !t.ui.contains(node) || !t.ui.is_shown(node) || t.rect(node).w <= 0.0 {
                continue;
            }
            t.click(node);
            for k in [Key::Down, Key::Enter, Key::Right, Key::Char('7'), Key::Enter, Key::Escape] {
                t.key(k);
            }
            t.advance(Duration::from_millis(1100));
            t.ui.paint();
            sent = log(&t);
        }
        assert!(sent.contains('('), "{} sent no signals", info.name);
    }
}

#[test]
fn the_sidebar_finds_and_opens_pages_that_remember_their_state() {
    let mut t = window();
    let root = t.ui.root();
    let button = preview::open(&mut t.ui, "Button");
    click(&mut t, button, "Earn");
    assert_eq!(text(&t, button, "Coins"), "Coins: 1");
    assert_eq!(log(&t), "Button.pressed()");

    click(&mut t, root, "Filter");
    t.type_text("split");
    let nodes: Handle<ItemList> = t.ui.get(root, "Nodes");
    assert_eq!(t.ui[nodes].get_items(), ["HSplitContainer", "VSplitContainer"]);
    let r = t.rect(nodes);
    t.click_at(vec2(r.center().x, r.y + 46.0));
    let split = t.ui.find(root, "VSplitContainer").unwrap();
    assert!(t.ui.is_shown(split) && !t.ui.props(button).visible);
    assert!(!log(&t).contains("pressed"), "the log starts over with each page");

    preview::open(&mut t.ui, "Button");
    assert_eq!(text(&t, button, "Coins"), "Coins: 1");

    choose(&mut t, root, "Look", 3);
    choose(&mut t, root, "Mode", 2);
    assert_eq!(t.ui.theme().control_height, Theme::pebble().control_height);
    assert!(t.ui.theme().palette.panel.luminance() < 0.1);
}

#[test]
fn the_log_counts_repeats_and_clears() {
    let (mut t, p) = page("HSlider");
    slide_to_end(&mut t, p, "C");
    // Pressing the track moves the slider, and so does each half of the drag.
    assert_eq!(log(&t), "HSlider.value_changed(120.0)  × 3");
    let root = t.ui.root();
    click(&mut t, root, "Clear");
    assert!(!log(&t).contains("HSlider"));
}

#[test]
fn button_page_earns_and_hires() {
    let (mut t, p) = page("Button");
    let hire = t.ui.find(p, "Hire").unwrap();
    (0..10).for_each(|_| click(&mut t, p, "Earn"));
    assert!(t.ui.is_enabled(hire));
    t.click(hire);
    assert!(!t.ui.is_enabled(hire));
    t.advance(Duration::from_secs(3));
    assert_eq!(text(&t, p, "Coins"), "Coins: 3, and 1 more every second");
    click(&mut t, p, "Reset");
    t.advance(Duration::from_secs(3));
    assert_eq!(text(&t, p, "Coins"), "Coins: 0");
    assert!(t.ui.next_tick().is_none(), "nobody is left to work");
}

#[test]
fn toggles_drive_each_other() {
    let (mut t, p) = page("CheckBox");
    click(&mut t, p, "Socks");
    assert_eq!(text(&t, p, "Summary"), "1 of 5 packed");
    click(&mut t, p, "All");
    assert_eq!(text(&t, p, "Summary"), "Ready to go");
    click(&mut t, p, "Socks");
    let all: Handle<CheckBox> = t.ui.get(p, "All");
    assert!(!t.ui[all].get_on());

    let (mut t, p) = page("Switch");
    click(&mut t, p, "Kitchen");
    click(&mut t, p, "Garden");
    assert_eq!(text(&t, p, "Power"), "Using 160 W");
    click(&mut t, p, "Main");
    click(&mut t, p, "Hall");
    assert_eq!(text(&t, p, "Power"), "Using 0 W");
    click(&mut t, p, "Main");
    assert_eq!(text(&t, p, "Power"), "Using 160 W");
}

#[test]
fn numbers_are_converted_rolled_and_guessed() {
    let (mut t, p) = page("OptionButton");
    assert_eq!(text(&t, p, "Result"), "26 miles = 41.8429 kilometres");
    choose(&mut t, p, "To", 2);
    assert_eq!(text(&t, p, "Result"), "26 miles = 41842.944 metres");
    click(&mut t, p, "Swap");
    assert_eq!(text(&t, p, "Result"), "26 metres = 0.0162 miles");

    let (mut t, p) = page("SpinBox");
    click(&mut t, p, "Roll");
    let total: usize = text(&t, p, "Total").trim_start_matches("Total: ").parse().unwrap();
    let dice: Vec<usize> = text(&t, p, "Dice").split(" + ").map(|d| d.parse().unwrap()).collect();
    assert_eq!((dice.len(), dice.iter().sum()), (3, total));

    let (mut t, p) = page("LineEdit");
    click(&mut t, p, "Guess");
    t.type_text("x");
    assert_eq!(text(&t, p, "Typing"), "“x” is not a number");
    t.key(Key::Backspace);
    let (mut low, mut high) = (1, 100);
    while !text(&t, p, "Answer").contains("it is!") {
        let n = (low + high) / 2;
        t.type_text(&format!("{n}\n"));
        match text(&t, p, "Answer") {
            a if a.starts_with("Higher") => low = n + 1,
            a if a.starts_with("Lower") => high = n - 1,
            _ => {}
        }
        assert!(low <= high + 1, "the game gave contradicting answers");
    }
}

#[test]
fn text_is_counted_and_sorted() {
    let (mut t, p) = page("TextEdit");
    click(&mut t, p, "Sort");
    let e: Handle<TextEdit> = t.ui.get(p, "Text");
    assert_eq!(t.ui[e].get_text(), "apples\ncherries\npears\nplums");
    click(&mut t, p, "Clear");
    t.click(e);
    t.type_text("one two\nthree");
    assert_eq!(text(&t, p, "Counts"), "Lines: 2   Words: 3   Characters: 13");
}

#[test]
fn sliders_move_each_other() {
    let (mut t, p) = page("HSlider");
    slide_to_end(&mut t, p, "F");
    assert_eq!((text(&t, p, "C text"), text(&t, p, "Water")), ("120 °C".into(), "Water boils".into()));

    let (mut t, p) = page("VSlider");
    choose(&mut t, p, "Preset", 1);
    assert_eq!(text(&t, p, "60 Hz level"), "+8 dB");
    click(&mut t, p, "Together");
    slide_to_end(&mut t, p, "15 kHz");
    assert_eq!((text(&t, p, "15 kHz level"), text(&t, p, "60 Hz level")), ("+12 dB".into(), "+12 dB".into()));
}

#[test]
fn rows_can_be_added_moved_and_removed() {
    let (mut t, p) = page("ItemList");
    let tasks: Handle<ItemList> = t.ui.get(p, "Tasks");
    click(&mut t, p, "New");
    t.type_text("Sleep\n");
    click(&mut t, p, "Up");
    click(&mut t, p, "Done");
    assert_eq!(t.ui[tasks].get_items(), ["Water the plants (done)", "Call the bank", "Sleep (done)", "Fix the fence"]);
    assert_eq!(text(&t, p, "Left"), "2 left");
    (0..4).for_each(|_| click(&mut t, p, "Remove"));
    assert_eq!((t.ui[tasks].get_items().len(), text(&t, p, "Left").as_str()), (0, "All done"));
    click(&mut t, p, "Remove");

    let (mut t, p) = page("PopupMenu");
    let songs = t.ui.find(p, "Songs").unwrap();
    let titles = |t: &Harness| t.ui.children(songs).iter().map(|s| text(t, *s, "Title")).collect::<Vec<_>>();
    let last = t.ui.children(songs)[2];
    choose(&mut t, last, "More", 0);
    assert_eq!(titles(&t), ["Last light", "Morning ferry", "Salt and rope"]);
    choose(&mut t, last, "More", 1);
    assert_eq!(titles(&t)[..2], ["Last light", "Last light"]);
    for (answer, left) in [("Keep", 4), ("Remove", 3)] {
        choose(&mut t, last, "More", 2);
        t.ui.layout();
        let dialog = std::iter::successors(t.ui.focused(), |n| t.ui.parent(*n)).last().unwrap();
        click(&mut t, dialog, answer);
        assert!(!t.ui.has_dialog());
        assert_eq!(titles(&t).len(), left);
    }
    click(&mut t, p, "Reset");
    assert_eq!(titles(&t), ["Morning ferry", "Salt and rope", "Last light"]);
}

#[test]
fn display_nodes_follow_their_controls() {
    let (mut t, p) = page("Label");
    let sample: Handle<Label> = t.ui.get(p, "Sample");
    let before = t.rect(sample).h;
    slide_to_end(&mut t, p, "Size");
    assert!(t.rect(sample).h > before * 3.0);
    click(&mut t, p, "Wrap");
    assert!(!t.ui[sample].get_autowrap());

    let (mut t, p) = page("ProgressBar");
    click(&mut t, p, "Go");
    t.advance(Duration::from_secs(2));
    click(&mut t, p, "Go");
    assert!(text(&t, p, "Status").starts_with("Paused at 3"), "{}", text(&t, p, "Status"));
    click(&mut t, p, "Go");
    slide_to_end(&mut t, p, "Speed");
    t.advance(Duration::from_secs(3));
    assert_eq!(text(&t, p, "Status"), "Finished");
    assert!(t.ui.next_tick().is_none());

    let (mut t, p) = page("TextureRect");
    let frame: Handle<TextureRect> = t.ui.get(p, "Frame");
    slide_to_end(&mut t, p, "Width");
    choose(&mut t, p, "Fit", 1);
    assert_eq!((t.rect(frame).w, t.ui[frame].get_fit()), (600.0, ImageFit::Contain));

    let (mut t, p) = page("ColorRect");
    let (rect, code): (Handle<ColorRect>, Handle<LineEdit>) = (t.ui.get(p, "Color"), t.ui.get(p, "Code"));
    slide_to_end(&mut t, p, "Red");
    assert_eq!((t.ui[rect].get_color(), t.ui[code].get_text()), (Color::hex(0xff6672), "ff6672"));
    t.click(code);
    t.key_with(Key::Char('a'), Mods::CTRL);
    t.type_text("#2f4fc0\n");
    let blue: Handle<HSlider> = t.ui.get(p, "Blue");
    assert_eq!((t.ui[rect].get_color(), t.ui[blue].get_value()), (Color::hex(0x2f4fc0), 192.0));

    let (mut t, p) = page("HSeparator");
    let journal = t.ui.find(p, "Journal").unwrap();
    click(&mut t, p, "Line");
    t.type_text("Slept.\n");
    assert_eq!(t.ui.children(journal).len(), 5);
    (0..3).for_each(|_| click(&mut t, p, "Undo"));
    assert_eq!(t.ui.children(journal).len(), 1);

    let (mut t, p) = page("VSeparator");
    let right = t.ui.find(p, "Right").unwrap();
    let before = t.rect(right).x;
    click(&mut t, p, "Lines");
    assert!(t.rect(right).x < before);
    click(&mut t, p, "Larger");
    let sample = t.ui.find(p, "Sample").unwrap();
    assert_eq!(t.ui.props(sample).style.font_size, Some(20.0));
}

#[test]
fn containers_rearrange_their_children() {
    let (mut t, p) = page("Control");
    let runner = t.ui.find(p, "Runner").unwrap();
    let start = t.rect(runner);
    t.click(runner);
    t.click(runner);
    assert!(t.rect(runner).x > start.x + 300.0 && t.rect(runner).y == start.y);

    for name in ["HBoxContainer", "VBoxContainer"] {
        let (mut t, p) = page(name);
        let row = t.ui.children(t.ui.find(p, "Frame").unwrap())[0];
        click(&mut t, p, "Add");
        let first = t.ui.children(row)[0];
        let before = t.rect(first);
        t.click(first);
        let after = t.rect(first);
        assert!(after.w * after.h > before.w * before.h * 2.0, "{name}");
        (0..5).for_each(|_| click(&mut t, p, "Remove"));
        assert!(t.ui.children(row).is_empty());
    }

    let (mut t, p) = page("MarginContainer");
    slide_to_end(&mut t, p, "Margin");
    assert_eq!(text_of_button(&t, p, "Inside"), "80 pixels on every side");

    let (mut t, p) = page("PanelContainer");
    let notes = t.ui.find(p, "Notes").unwrap();
    click(&mut t, p, "Add");
    let first = t.ui.children(notes)[0];
    click(&mut t, first, "Dismiss");
    assert_eq!(t.ui.children(notes).len(), 2);

    let (mut t, p) = page("CenterContainer");
    let block = t.ui.find(p, "Block").unwrap();
    let before = t.rect(block);
    slide_to_end(&mut t, p, "Width");
    assert_eq!((t.rect(block).w, t.rect(block).center()), (400.0, before.center()));
}

#[test]
fn splits_scrolls_and_tabs_follow_buttons_and_hands() {
    let (mut t, p) = page("HSplitContainer");
    click(&mut t, p, "Even");
    let size = t.ui.find(p, "Size").unwrap();
    let first = t.ui.parent(size).unwrap();
    let r = t.rect(first);
    t.drag(vec2(r.right() + 5.0, r.center().y), vec2(r.right() - 55.0, r.center().y));
    assert_eq!((t.rect(first).w, text(&t, p, "Size")), (r.w - 60.0, format!("{} px", r.w - 60.0)));

    let (mut t, p) = page("ScrollContainer");
    let scroll: Handle<ScrollContainer> = t.ui.get(p, "Scroll");
    click(&mut t, p, "More");
    click(&mut t, p, "Bottom");
    t.ui.layout();
    assert!(t.ui[scroll].offset() > 0.0);
    let last = *t.ui.children(t.ui.find(p, "Rows").unwrap()).last().unwrap();
    t.click(last);
    assert_eq!(text(&t, p, "Ticked"), "1 of 40 ticked");

    let (mut t, p) = page("TabContainer");
    click(&mut t, p, "Next");
    click(&mut t, p, "Olives");
    click(&mut t, p, "Goat cheese");
    click(&mut t, p, "Next");
    assert_eq!(text(&t, p, "Summary"), "Medium pizza with olives, goat cheese");
    assert_eq!(text(&t, p, "Price"), "Total: 14");
    assert_eq!(text_of_button(&t, p, "Next"), "Start a new order");
    click(&mut t, p, "Next");
    assert_eq!(text(&t, p, "Summary"), "Medium pizza with no extras");
}

#[test]
fn lights_out_flips_neighbours_and_can_be_won() {
    let (mut t, p) = page("GridContainer");
    let grid = t.ui.find(p, "Grid").unwrap();
    let cells = t.ui.children(grid).to_vec();
    assert_eq!(cells.len(), 25);
    let lit = |t: &Harness| cells.iter().map(|c| t.ui.props(*c).variation == "primary").collect::<Vec<_>>();
    let before = lit(&t);
    t.click(cells[6]);
    let after = lit(&t);
    let flipped: Vec<_> = (0..25).filter(|i| before[*i] != after[*i]).collect();
    assert_eq!(flipped, [1, 5, 6, 7, 11]);
    // Leave one press to go, then make it.
    for (i, c) in cells.iter().enumerate() {
        let on = [0, 1, 5].contains(&i);
        t.ui.props_mut(*c).variation = if on { "primary" } else { "" }.into();
    }
    t.click(cells[0]);
    assert_eq!(text(&t, p, "Status"), "Solved! Moves: 2");
}

fn text_of_button(t: &Harness, p: NodeId, name: &str) -> String {
    let b: Handle<Button> = t.ui.get(p, name);
    t.ui[b].get_text().clone()
}

#[test]
fn every_node_is_in_the_reference() {
    let reference = include_str!("../docs/nodes.md");
    // The README has those on looks.
    for p in preview::PAGES.iter().filter(|p| !["Themes", "Shaders"].contains(&p.name)) {
        assert!(reference.contains(&format!("\n### {}\n", p.name)), "docs/nodes.md has no section on {}", p.name);
    }
}

#[test]
fn gl_view_asks_for_frames_until_the_speed_is_zero() {
    let (mut t, p) = page("GlView");
    let speed: Handle<HSlider> = t.ui.get(p, "Speed");
    t.ui.paint();
    t.advance(Duration::from_millis(20));
    assert!(t.ui.needs_redraw());
    t.ui[speed].set_value(0.0);
    t.ui.paint();
    t.advance(Duration::from_millis(100));
    assert!(!t.ui.needs_redraw());
}

/// Replaces what is in a text field of a page.
fn retype(t: &mut Harness, p: NodeId, name: &str, text: &str) {
    click(t, p, name);
    t.key_with(Key::Char('a'), Mods::CTRL);
    t.type_text(text);
}

#[test]
fn themes_change_as_you_type() {
    let (mut t, p) = page("Themes");
    let sample = t.ui.find(p, "Sample").unwrap();
    assert_eq!(text(&t, p, "Problem"), "");
    let before = t.ui.theme_of(sample).palette;
    retype(&mut t, p, "Text", "radius = 11");
    assert_eq!(t.ui.theme_of(sample).radius, 11.0);
    assert_ne!(t.ui.theme_of(sample).palette, before);
    t.type_text("\nradios = 3");
    assert!(text(&t, p, "Problem").starts_with("line 2"), "{}", text(&t, p, "Problem"));
    assert_eq!(t.ui.theme_of(sample).radius, 11.0);
    assert_eq!(t.ui.theme().radius, 0.0, "only the sample");
}

#[test]
fn shaders_run_as_you_type() {
    let (mut t, p) = page("Shaders");
    t.ui.set_motion(true);
    t.ui.paint();
    assert!(t.ui.needs_redraw(), "the first one moves");
    retype(&mut t, p, "Text", "vec4 paint(vec2 uv, vec4 base) { return base; }");
    t.ui.set_motion(false);
    t.ui.paint();
    assert!(!t.ui.needs_redraw());
}

#[test]
fn virtual_list_fills_playlists() {
    let (mut t, p) = page("VirtualList");
    t.ui.layout();
    let [library, playlists] = ["Library", "Playlists"].map(|n| {
        let panel = t.ui.find(p, n).unwrap();
        t.ui.cast::<VirtualList>(t.ui.children(panel)[0]).unwrap()
    });
    let playing = t.ui.find(p, "Playing").unwrap();
    let (from, card) = (t.rect(library).pos() + vec2(80.0, 72.0), t.rect(playing).center());
    let to = t.rect(playlists).pos() + vec2(60.0, 54.0);
    t.ui[library].set_selected([1, 2]);
    t.drag(from, to);
    t.drag(card, to);
    t.ui.layout();
    let songs: Vec<_> = t.ui.children(playlists).iter().map(|r| text(&t, *r, "Songs")).collect();
    assert_eq!(songs, ["12", "51", "7"]);
}

#[test]
fn virtual_list_fills_a_queue() {
    let (mut t, p) = page("VirtualList");
    let [library, queue] = ["Library", "Queue"].map(|n| {
        let panel = t.ui.find(p, n).unwrap();
        t.ui.cast::<VirtualList>(t.ui.children(panel)[0]).unwrap()
    });
    t.ui.layout();
    let title = |t: &Harness, list: Handle<VirtualList>, i: usize| text(t, t.ui.children(list)[i], "Title");
    let row =
        |t: &mut Harness, list: Handle<VirtualList>, i: usize| t.rect(list).pos() + vec2(80.0, i as f32 * 48.0 + 24.0);
    // Two songs dragged between the first two, then one by double click.
    let (a, b) = (title(&t, library, 1), title(&t, library, 2));
    t.ui[library].set_selected([1, 2]);
    let (from, to) = (row(&mut t, library, 1), row(&mut t, queue, 1) - vec2(0.0, 20.0));
    t.drag(from, to);
    t.ui.layout();
    assert_eq!((title(&t, queue, 1), title(&t, queue, 2), t.ui[queue].get_count()), (a, b.clone(), 6));
    let at = row(&mut t, library, 5);
    t.double_click_at(at);
    assert_eq!(t.ui[queue].get_count(), 7);
    // To the top with the keyboard, and out again with its button.
    let at = row(&mut t, queue, 2);
    t.click_at(at);
    t.key_with(Key::Up, Mods::ALT);
    t.key_with(Key::Up, Mods::ALT);
    t.ui.layout();
    assert_eq!(title(&t, queue, 0), b);
    let out = t.ui.get::<Button>(t.ui.children(queue)[0], "Do");
    t.click(out);
    t.ui.layout();
    assert_ne!(title(&t, queue, 0), b);
    assert_eq!(t.ui[queue].get_count(), 6);
}
