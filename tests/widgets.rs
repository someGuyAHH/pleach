//! Widgets used the way a person would.

use std::time::Duration;

use pleach::{prelude::*, testing::Harness};

fn window() -> (Harness, NodeId) {
    let mut t = Harness::new(400.0, 300.0);
    let root = t.ui.root();
    let col = t.ui.add(root, VBoxContainer::new());
    t.ui.insert_state(Vec::<String>::new());
    (t, col.id())
}

fn log(ui: &mut Ui, v: impl std::fmt::Debug) {
    ui.state_mut::<Vec<String>>().push(format!("{v:?}"));
}

fn logged(t: &mut Harness) -> Vec<String> {
    std::mem::take(t.ui.state_mut())
}

#[test]
fn buttons_work_with_mouse_and_keyboard() {
    let (mut t, col) = window();
    let b = t.ui.add(col, Button::new("Go"));
    let c = t.ui.add(col, CheckBox::new("Check"));
    let s = t.ui.add(col, Switch::new("Switch").on(true));
    t.ui.connect(b, Button::PRESSED, |ui, _| log(ui, "pressed"));
    t.ui.connect(c, CheckBox::TOGGLED, log);
    t.ui.connect(s, Switch::TOGGLED, log);
    t.click(b);
    t.key(Key::Enter);
    t.key(Key::Tab);
    t.key(Key::Space);
    t.click(s);
    assert_eq!(logged(&mut t), ["\"pressed\"", "\"pressed\"", "true", "false"]);
    assert!(t.ui[c].get_on() && !t.ui[s].get_on());
}

#[test]
fn option_button_opens_a_menu_and_takes_the_choice() {
    let (mut t, col) = window();
    let o = t.ui.add(col, OptionButton::new(["One", "Two", "Three"]));
    let below = t.ui.add(col, Button::new("Below").v_expand(true));
    t.ui.connect(o, OptionButton::ITEM_SELECTED, log);
    t.ui.connect(below, Button::PRESSED, |ui, _| log(ui, "below"));
    let r = t.rect(o);
    t.click(o);
    assert!(t.ui.has_popup());
    // The second row: rows are 28 px high and start 4 px inside a menu that opens 3 px below.
    t.click_at(vec2(40.0, r.bottom() + 3.0 + 4.0 + 28.0 * 1.5));
    assert!(!t.ui.has_popup());
    assert_eq!((logged(&mut t), t.ui[o].selected_text()), (vec!["1".into()], Some("Two")));
    assert_eq!(t.ui.focused(), Some(o.id()));

    // Keyboard only.
    t.key(Key::Down);
    t.key(Key::Down);
    t.key(Key::Enter);
    assert_eq!((logged(&mut t), t.ui[o].get_selected()), (vec!["2".into()], &Some(2)));

    // A click elsewhere only closes the menu.
    t.click(o);
    t.click(below);
    assert!(!t.ui.has_popup() && logged(&mut t).is_empty());
    t.click(o);
    t.key(Key::Escape);
    assert!(!t.ui.has_popup() && logged(&mut t).is_empty());
}

#[test]
fn a_menu_near_the_bottom_opens_upwards_and_a_long_one_scrolls() {
    let mut t = Harness::new(300.0, 200.0);
    let root = t.ui.root();
    let col = t.ui.add(root, VBoxContainer::new().align(Align::End));
    let o = t.ui.add(col, OptionButton::new(["One", "Two", "Three"]));
    t.ui.insert_state(0usize);
    t.ui.connect(o, OptionButton::ITEM_SELECTED, |ui, i| *ui.state_mut() = i);
    let top = t.rect(o).y;
    t.click(o);
    t.click_at(vec2(40.0, top - 12.0));
    assert_eq!(*t.ui.state::<usize>(), 2);

    t.ui[o].set_items((0..50).map(|i| format!("Item {i}")));
    t.click(o);
    t.key(Key::End);
    t.key(Key::Enter);
    assert_eq!(*t.ui.state::<usize>(), 49);
}

#[test]
fn line_edit_types_selects_and_submits() {
    let (mut t, col) = window();
    let e = t.ui.add(col, LineEdit::new("").placeholder("Name"));
    t.ui.connect(e, LineEdit::TEXT_CHANGED, log);
    t.ui.connect(e, LineEdit::SUBMITTED, |ui, s| log(ui, format!("submit {s}")));
    t.click(e);
    t.type_text("ab c");
    assert_eq!(logged(&mut t), ["\"a\"", "\"ab\"", "\"ab \"", "\"ab c\""]);
    let r = t.rect(e);
    t.double_click_at(vec2(r.x + 14.0, r.center().y));
    t.type_text("x");
    t.key(Key::Enter);
    assert_eq!(logged(&mut t), ["\"x c\"", "\"submit x c\""]);
    t.key_with(Key::Char('z'), Mods::CTRL);
    assert_eq!(t.ui[e].get_text(), "ab c");
    t.key_with(Key::Char('a'), Mods::CTRL);
    t.key_with(Key::Char('x'), Mods::CTRL);
    assert_eq!(t.ui[e].get_text(), "");
    assert_eq!(t.ui.clipboard().get().as_deref(), Some("ab c"));
    t.key_with(Key::Char('v'), Mods::CTRL);
    t.key_with(Key::Char('v'), Mods::CTRL);
    assert_eq!(t.ui[e].get_text(), "ab cab c");
}

#[test]
fn line_edit_drag_selects_and_long_text_follows_the_caret() {
    let (mut t, col) = window();
    let e = t.ui.add(col, LineEdit::new("hello").h(Align::Start));
    let r = t.rect(e);
    t.drag(vec2(r.x + 2.0, r.center().y), vec2(r.right() + 50.0, r.center().y));
    t.type_text("W");
    assert_eq!(t.ui[e].get_text(), "W");
    t.type_text(&"w".repeat(60));
    t.ui.paint();
    // With the end scrolled into view, clicking near the right edge lands near the end.
    t.click_at(vec2(r.right() - 12.0, r.center().y));
    t.type_text("|");
    let at = t.ui[e].get_text().find('|').unwrap();
    assert!(at > 55, "clicked at {at}");
}

#[test]
fn read_only_text_cannot_be_changed() {
    let (mut t, col) = window();
    let e = t.ui.add(col, LineEdit::new("fixed").read_only(true));
    t.click(e);
    t.type_text("no");
    t.key(Key::Backspace);
    assert_eq!(t.ui[e].get_text(), "fixed");
}

#[test]
fn text_edit_moves_between_lines() {
    let (mut t, col) = window();
    let e = t.ui.add(col, TextEdit::new("first\nx\nthird line").v_expand(true));
    t.click_at(vec2(12.0, 12.0));
    t.key(Key::End);
    t.key(Key::Down);
    t.key(Key::Down);
    // The caret went through the short line and kept its column.
    t.type_text("|");
    let text = t.ui[e].get_text().to_owned();
    let last = text.lines().last().unwrap();
    assert!((4..=7).contains(&last.find('|').unwrap()), "{text:?}");
    t.key_with(Key::Home, Mods::CTRL);
    t.type_text("A\nB");
    assert!(t.ui[e].get_text().starts_with("A\nBfirst\n"));
    t.key_with(Key::End, Mods::CTRL);
    t.type_text("\nend");
    assert!(t.ui[e].get_text().ends_with("\nend"));
}

#[test]
fn text_edit_home_and_end_stay_on_a_wrapped_line() {
    let mut t = Harness::new(160.0, 200.0);
    let root = t.ui.root();
    let e = t.ui.add(root, TextEdit::new("alpha beta gamma delta epsilon zeta"));
    t.click_at(vec2(60.0, 18.0));
    t.key(Key::End);
    t.type_text("]");
    t.key(Key::Home);
    t.type_text("[");
    let text = t.ui[e].get_text();
    assert!(text.starts_with('[') && text.find(']').unwrap() < 24, "{text:?}");
}

#[test]
fn text_edit_scrolls_to_the_caret() {
    let mut t = Harness::new(200.0, 100.0);
    let root = t.ui.root();
    let e = t.ui.add(root, TextEdit::new((0..40).map(|i| format!("line {i}\n")).collect::<String>()));
    t.click_at(vec2(20.0, 20.0));
    t.key_with(Key::End, Mods::CTRL);
    t.ui.paint();
    // The last line is now in view, so a click at the bottom lands there.
    t.click_at(vec2(60.0, 90.0));
    t.type_text("!");
    assert!(t.ui[e].get_text().ends_with('!'), "{:?}", t.ui[e].get_text());
}

#[test]
fn spin_box_steps_types_and_repeats() {
    let (mut t, col) = window();
    let s = t.ui.add(col, SpinBox::new(0.0, 20.0, 5.0));
    t.ui.connect(s, SpinBox::VALUE_CHANGED, log);
    let r = t.rect(s);
    let (up, down) = (vec2(r.right() - 16.0, r.center().y), vec2(r.right() - 44.0, r.center().y));
    t.click_at(up);
    t.click_at(down);
    t.click_at(down);
    assert_eq!(logged(&mut t), ["6.0", "5.0", "4.0"]);
    t.click_at(vec2(r.x + 20.0, r.center().y));
    t.key_with(Key::Char('a'), Mods::CTRL);
    t.type_text("99");
    assert!(logged(&mut t).is_empty(), "nothing is final while typing");
    t.key(Key::Enter);
    assert_eq!(logged(&mut t), ["20.0"]);
    t.type_text("oops");
    t.key(Key::Enter);
    assert_eq!((logged(&mut t).len(), t.ui[s].get_value()), (0, 20.0));
    t.key(Key::Down);
    assert_eq!(t.ui[s].get_value(), 19.0);
    // Holding a button keeps stepping until it is released.
    t.move_to(down);
    t.press();
    t.advance(Duration::from_millis(800));
    t.release();
    let held = t.ui[s].get_value();
    assert!(held < 15.0, "{held}");
    t.advance(Duration::from_millis(500));
    assert_eq!(t.ui[s].get_value(), held);
}

#[test]
fn spin_box_commits_when_focus_leaves() {
    let (mut t, col) = window();
    let s = t.ui.add(col, SpinBox::new(0.0, 100.0, 5.0));
    let b = t.ui.add(col, Button::new("Next"));
    t.click(s);
    t.key_with(Key::Char('a'), Mods::CTRL);
    t.type_text("42");
    t.click(b);
    assert_eq!(t.ui[s].get_value(), 42.0);
}

#[test]
fn slider_drags_to_both_ends() {
    let (mut t, col) = window();
    let s = t.ui.add(col, HSlider::new(10.0, 20.0, 15.0));
    let r = t.rect(s);
    t.drag(r.center(), vec2(r.right() + 40.0, r.center().y));
    assert_eq!(t.ui[s].get_value(), 20.0);
    t.drag(vec2(r.right() - 4.0, r.center().y), vec2(-40.0, r.center().y));
    assert_eq!(t.ui[s].get_value(), 10.0);
    t.key(Key::End);
    assert_eq!(t.ui[s].get_value(), 20.0);

    let v = t.ui.add(col, VSlider::new(0.0, 10.0, 0.0));
    let r = t.rect(v);
    t.drag(vec2(r.center().x, r.bottom() - 3.0), vec2(r.center().x, r.y - 20.0));
    assert_eq!(t.ui[v].get_value(), 10.0);
}

#[test]
fn item_list_selects_scrolls_and_activates() {
    let (mut t, col) = window();
    let l = t.ui.add(col, ItemList::new((0..30).map(|i| format!("Row {i}"))));
    t.ui.connect(l, ItemList::ITEM_SELECTED, log);
    t.ui.connect(l, ItemList::ITEM_ACTIVATED, |ui, i| log(ui, format!("open {i}")));
    t.click_at(vec2(30.0, 10.0));
    t.key(Key::Down);
    t.key(Key::End);
    t.key(Key::Enter);
    assert_eq!(logged(&mut t), ["0", "1", "29", "\"open 29\""]);
    t.ui.paint();
    // The last row was scrolled into view, so the bottom of the list shows it.
    let r = t.rect(l);
    t.double_click_at(vec2(30.0, r.bottom() - 10.0));
    assert_eq!(logged(&mut t), ["\"open 29\""]);
    t.scroll(l, -10_000.0);
    t.click_at(vec2(30.0, 10.0));
    assert_eq!(logged(&mut t), ["0"]);
    t.ui[l].set_items(["only"]);
    assert_eq!(t.ui[l].get_selected(), Some(0));
}

#[test]
fn scroll_bar_can_be_dragged() {
    let mut t = Harness::new(100.0, 100.0);
    let root = t.ui.root();
    let s = t.ui.add(root, ScrollContainer::new());
    let col = t.ui.add(s, VBoxContainer::new());
    for i in 0..30 {
        t.ui.add(col, Button::new(format!("{i}")));
    }
    t.drag(vec2(93.0, 10.0), vec2(93.0, 300.0));
    t.ui.layout();
    let end = t.ui[s].offset();
    assert_eq!(end, t.rect(col).h - 100.0);
    t.drag(vec2(93.0, 90.0), vec2(93.0, -50.0));
    t.ui.layout();
    assert_eq!(t.ui[s].offset(), 0.0);
}

#[test]
fn keyboard_focus_scrolls_into_view() {
    let mut t = Harness::new(200.0, 100.0);
    let root = t.ui.root();
    let s = t.ui.add(root, ScrollContainer::new());
    let col = t.ui.add(s, VBoxContainer::new());
    let buttons: Vec<_> = (0..20).map(|i| t.ui.add(col, Button::new(format!("{i}")))).collect();
    t.key_with(Key::Tab, Mods::SHIFT);
    let r = t.rect(buttons[19]);
    assert!(r.y >= 0.0 && r.bottom() <= 100.0, "{r:?}");
}

#[test]
fn wheel_passes_to_the_outer_container_at_the_end() {
    let mut t = Harness::new(200.0, 150.0);
    let root = t.ui.root();
    let outer = t.ui.add(root, ScrollContainer::new());
    let col = t.ui.add(outer, VBoxContainer::new());
    let list = t.ui.add(col, ItemList::new((0..4).map(|i| i.to_string())));
    t.ui.add(col, Control.min_size(vec2(10.0, 400.0)));
    t.scroll(list, 1000.0);
    assert_eq!(t.ui[outer].offset(), 0.0);
    t.scroll(list, 30.0);
    assert_eq!(t.ui[outer].offset(), 30.0);
}

#[test]
fn tabs_switch_by_click_and_arrow() {
    let (mut t, col) = window();
    let tabs = t.ui.add(col, TabContainer::new());
    for n in ["One", "Two", "Three"] {
        t.ui.add(tabs, Label::new(n).name(n));
    }
    t.ui.connect(tabs, TabContainer::TAB_CHANGED, log);
    t.click_at(vec2(80.0, 16.0));
    t.key(Key::Right);
    t.key(Key::Right);
    assert_eq!((logged(&mut t), t.ui[tabs].get_current()), (vec!["1".into(), "2".into()], 2));
}

#[test]
fn tooltip_appears_after_a_pause_and_goes_away() {
    let (mut t, col) = window();
    let b = t.ui.add(col, Button::new("Help").tooltip("Explains it"));
    let shapes = |t: &mut Harness| t.ui.paint().items.len();
    t.hover(b);
    let before = shapes(&mut t);
    t.advance(Duration::from_millis(300));
    assert_eq!(shapes(&mut t), before);
    t.advance(Duration::from_millis(400));
    assert!(t.ui.needs_redraw());
    assert!(shapes(&mut t) > before);
    t.press();
    t.release();
    t.move_to(vec2(200.0, 250.0));
    assert!(shapes(&mut t) <= before);
}

#[test]
fn caret_blinks_only_while_a_field_has_focus() {
    let (mut t, col) = window();
    let e = t.ui.add(col, LineEdit::new("abc"));
    t.ui.paint();
    assert!(t.ui.next_tick().is_none());
    t.click(e);
    let on = t.ui.paint().items.len();
    assert!(t.ui.next_tick().is_some());
    t.advance(Duration::from_millis(540));
    assert!(t.ui.needs_redraw());
    assert_eq!(t.ui.paint().items.len(), on - 1);
}

#[test]
fn arrow_keys_do_nothing_in_a_tab_container_without_visible_tabs() {
    let mut t = Harness::new(300.0, 200.0);
    let root = t.ui.root();
    let tabs = t.ui.add(root, TabContainer::new());
    t.ui.focus(tabs);
    t.key(Key::Right);
    t.key(Key::Left);
    t.ui.add(tabs, Label::new("").name("Hidden").visible(false));
    t.key(Key::Right);
    assert_eq!(t.ui[tabs].get_current(), 0);
}

/// Something larger than the window in a scroll container.
fn scrolled(scroll: ScrollContainer, size: (f32, f32)) -> (Harness, Handle<ScrollContainer>, NodeId) {
    let mut t = Harness::new(200.0, 100.0);
    let root = t.ui.root();
    let scroll = t.ui.add(root, scroll);
    let inside = t.ui.add(scroll, ColorRect::new(Color::BLACK).min_size(size)).id();
    t.ui.layout();
    (t, scroll, inside)
}

fn wheel(t: &mut Harness, x: f32, y: f32) {
    t.move_to(vec2(50.0, 50.0));
    t.ui.input(pleach::Input::Scrolled(vec2(x, y)));
    t.ui.layout();
}

#[test]
fn scrolling_goes_sideways_if_asked_to() {
    let (mut t, scroll, inside) = scrolled(ScrollContainer::new().horizontal(true), (500.0, 300.0));
    wheel(&mut t, 30.0, 20.0);
    assert_eq!(t.ui.rect(inside).pos(), vec2(-30.0, -20.0));
    let shift = |on| pleach::Input::Mods(if on { Mods::SHIFT } else { Mods::NONE });
    t.ui.input(shift(true));
    wheel(&mut t, 0.0, 15.0);
    t.ui.input(shift(false));
    assert_eq!((t.ui[scroll].offset_x(), t.ui[scroll].offset()), (45.0, 20.0));
    // Far enough to the end, but not past it. The bars take 14 pixels each.
    wheel(&mut t, 9999.0, 9999.0);
    assert_eq!(t.ui.rect(inside).pos(), vec2(186.0 - 500.0, 86.0 - 300.0));
    t.ui[scroll].scroll_to_x(10.0);
    t.ui.layout();
    assert_eq!(t.ui.rect(inside).x, -10.0);
}

#[test]
fn both_bars_can_be_dragged() {
    let (mut t, scroll, _) = scrolled(ScrollContainer::new().horizontal(true), (400.0, 400.0));
    t.drag(vec2(10.0, 94.0), vec2(150.0, 94.0));
    assert!(t.ui[scroll].offset_x() > 100.0 && t.ui[scroll].offset() == 0.0);
    let x = t.ui[scroll].offset_x();
    t.drag(vec2(194.0, 8.0), vec2(194.0, 50.0));
    assert!(t.ui[scroll].offset() > 50.0 && t.ui[scroll].offset_x() == x);
}

#[test]
fn a_strip_that_only_goes_sideways_leaves_the_wheel_to_the_page() {
    let (mut t, page, column) = scrolled(ScrollContainer::new(), (10.0, 10.0));
    t.ui.remove(column);
    let column = t.ui.add(page, VBoxContainer::new());
    let strip = t.ui.add(column, ScrollContainer::new().horizontal(true).vertical(false));
    let last = {
        let row = t.ui.add(strip, HBoxContainer::new());
        (0..5).map(|_| t.ui.add(row, Button::new("A card").min_size((90.0, 60.0)))).last().unwrap()
    };
    t.ui.add(column, ColorRect::new(Color::BLACK).min_size((10.0, 300.0)));
    assert_eq!(t.rect(strip).h, 74.0, "as high as its content and the bar");
    wheel(&mut t, 0.0, 15.0);
    assert_eq!((t.ui[page].offset(), t.ui[strip].offset_x()), (15.0, 0.0));
    wheel(&mut t, 12.0, 0.0);
    assert_eq!((t.ui[page].offset(), t.ui[strip].offset_x()), (15.0, 12.0));
    t.ui.reveal(last);
    let (card, view) = (t.rect(last), t.rect(strip));
    assert!(card.x >= view.x && card.right() <= view.right(), "{card:?} in {view:?}");
}

/// A slider from 0 to 100 that writes down what it sends.
fn told(width: f32) -> (Harness, Handle<HSlider>) {
    let mut t = Harness::new(width, 40.0);
    t.ui.insert_state(Vec::<String>::new());
    let root = t.ui.root();
    let s = t.ui.add(root, HSlider::new(0.0, 100.0, 20.0));
    let signals = [(HSlider::DRAG_STARTED, "start"), (HSlider::VALUE_CHANGED, "value"), (HSlider::DRAG_ENDED, "end")];
    for (signal, name) in signals {
        t.ui.connect(s, signal, move |ui, v| ui.state_mut::<Vec<String>>().push(format!("{name} {v}")));
    }
    t.ui.layout();
    (t, s)
}

/// The middle of a slider's handle at a value. Handles are 14 pixels wide.
fn spot(width: f32, value: f32) -> Vec2 {
    vec2(7.0 + (width - 14.0) * value / 100.0, 20.0)
}

fn heard(t: &mut Harness) -> Vec<String> {
    std::mem::take(t.ui.state_mut())
}

#[test]
fn a_slider_tells_when_a_drag_starts_and_ends() {
    let (mut t, s) = told(114.0);
    t.move_to(spot(114.0, 20.0));
    t.press();
    assert!(t.ui[s].is_dragging());
    t.move_to(spot(114.0, 30.0));
    t.move_to(vec2(500.0, 300.0));
    t.release();
    assert!(!t.ui[s].is_dragging());
    assert_eq!(heard(&mut t), ["start 20", "value 30", "value 100", "end 100"]);
    t.click_at(spot(114.0, 50.0));
    assert_eq!(heard(&mut t), ["start 100", "value 50", "end 50"]);
    t.click_at(spot(114.0, 50.0));
    assert_eq!(heard(&mut t), ["start 50", "end 50"], "a click that changes nothing still says so");
    t.key(Key::Right);
    assert_eq!(heard(&mut t), ["value 51"], "keys do not drag");
}

#[test]
fn setting_the_value_does_not_fight_a_drag() {
    let (mut t, s) = told(114.0);
    t.ui[s].set_value(40.0);
    assert!(heard(&mut t).is_empty(), "code does not send signals");
    t.move_to(spot(114.0, 40.0));
    t.press();
    t.move_to(spot(114.0, 70.0));
    t.ui[s].set_value(41.0);
    assert_eq!(t.ui[s].get_value(), 70.0);
    t.release();
    assert_eq!(t.ui[s].get_value(), 70.0, "what the user picked stays");
    t.ui[s].set_value(42.0);
    assert_eq!(t.ui[s].get_value(), 42.0);
}

#[test]
fn a_drag_ends_even_if_the_slider_is_disabled_or_hidden_meanwhile() {
    for hide in [false, true] {
        let (mut t, s) = told(114.0);
        t.move_to(spot(114.0, 20.0));
        t.press();
        if hide {
            t.ui.hide(s)
        } else {
            t.ui.set_disabled(s, true)
        }
        t.release();
        assert_eq!(heard(&mut t), ["start 20", "end 20"]);
        assert!(!t.ui[s].is_dragging());
    }
}

#[test]
fn losing_the_window_lets_go_of_everything() {
    let (mut t, s) = told(114.0);
    t.move_to(spot(114.0, 20.0));
    t.press();
    t.ui.input(pleach::Input::FocusLost);
    assert!(!t.ui[s].is_dragging());
    t.move_to(spot(114.0, 60.0));
    t.release();
    assert_eq!(heard(&mut t), ["start 20", "end 20"]);

    let mut t = Harness::new(100.0, 40.0);
    t.ui.insert_state(0);
    let root = t.ui.root();
    let b = t.ui.add(root, Button::new("Press"));
    t.ui.connect(b, Button::PRESSED, |ui, _| *ui.state_mut::<i32>() += 1);
    t.hover(b);
    t.press();
    t.ui.input(pleach::Input::FocusLost);
    t.release();
    assert_eq!(*t.ui.state::<i32>(), 0, "that is no click");
}
