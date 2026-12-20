//! Knowing that the pointer is over a node or anything inside it.

use std::time::Duration;

use pleach::{prelude::*, testing::Harness};

type Log = Vec<(&'static str, bool)>;

/// A player: a panel along the bottom of an area, with a button in it.
fn player() -> (Harness, Handle<Control>, Handle<PanelContainer>, Handle<Button>) {
    let mut t = Harness::new(400.0, 300.0);
    t.ui.insert_state(Log::new());
    let root = t.ui.root();
    let area = t.ui.add(root, Control.min_size((200.0, 200.0)).h(Align::Start).v(Align::Start));
    let bar = t.ui.add(area, PanelContainer::new().min_size((0.0, 60.0)).anchor(Anchor::BottomWide, 0.0));
    let button = t.ui.add(bar, Button::new("Play").h(Align::Center).v(Align::Center));
    (t, area, bar, button)
}

fn log(t: &mut Harness, node: impl Into<NodeId>, name: &'static str) -> Connection {
    t.ui.on_pointer_over(node, move |ui, over| ui.state_mut::<Log>().push((name, over)))
}

fn take(t: &mut Harness) -> Log {
    std::mem::take(t.ui.state_mut::<Log>())
}

#[test]
fn a_parent_stays_under_the_pointer_while_it_is_over_a_child() {
    let (mut t, area, bar, button) = player();
    log(&mut t, area, "area");
    log(&mut t, bar, "bar");
    t.move_to(vec2(100.0, 20.0));
    assert_eq!(take(&mut t), [("area", true)]);
    t.hover(button);
    assert_eq!(take(&mut t), [("bar", true)]);
    assert!(t.ui.is_pointer_over(area) && t.ui.is_pointer_over(bar) && t.ui.is_pointer_over(button));
    t.move_to(vec2(5.0, 195.0));
    assert_eq!(take(&mut t), [], "from the button to the panel around it");
    t.move_to(vec2(300.0, 20.0));
    assert_eq!(take(&mut t), [("area", false), ("bar", false)]);
    assert!(!t.ui.is_pointer_over(area));
}

#[test]
fn it_works_for_nodes_that_let_the_pointer_through() {
    let mut t = Harness::new(200.0, 100.0);
    let root = t.ui.root();
    let label = t.ui.add(root, Label::new("Just text"));
    let c = t.rect(label).center();
    t.move_to(c);
    assert!(t.ui.is_pointer_over(label));
    assert_eq!(t.ui.cursor(), Cursor::Arrow);
}

#[test]
fn something_in_front_covers_a_node() {
    let mut t = Harness::new(200.0, 100.0);
    let root = t.ui.root();
    let area = t.ui.add(root, Control);
    let behind = t.ui.add(area, Button::new("Behind").anchor(Anchor::FullRect, 0.0));
    let front = t.ui.add(area, Button::new("Front").anchor(Anchor::FullRect, 0.0));
    t.move_to(vec2(50.0, 50.0));
    assert!(t.ui.is_pointer_over(front) && !t.ui.is_pointer_over(behind));
}

#[test]
fn a_hidden_pointer_is_over_nothing() {
    let (mut t, area, ..) = player();
    log(&mut t, area, "area");
    t.ui.hide_pointer_after(Duration::from_secs(2));
    t.move_to(vec2(100.0, 20.0));
    take(&mut t);
    t.advance(Duration::from_secs(3));
    assert_eq!(take(&mut t), [("area", false)]);
    t.move_to(vec2(101.0, 20.0));
    assert_eq!(take(&mut t), [("area", true)]);
}

#[test]
fn pressing_a_button_brings_a_hidden_pointer_back() {
    let (mut t, area, ..) = player();
    log(&mut t, area, "area");
    t.move_to(vec2(100.0, 20.0));
    t.ui.hide_pointer();
    t.press();
    assert_eq!(take(&mut t), [("area", true), ("area", false), ("area", true)]);
}

#[test]
fn the_wait_for_hiding_can_be_changed_from_the_handler() {
    let (mut t, _, bar, button) = player();
    let rest = Duration::from_secs(2);
    t.ui.hide_pointer_after(rest);
    t.ui.on_pointer_over(bar, move |ui, over| ui.hide_pointer_after((!over).then_some(rest)));
    t.hover(button);
    t.advance(rest * 2);
    assert!(!t.ui.is_pointer_hidden(), "it stays while it rests on the controls");
    t.move_to(vec2(100.0, 20.0));
    t.advance(Duration::from_millis(1900));
    assert!(!t.ui.is_pointer_hidden());
    t.advance(Duration::from_millis(200));
    assert!(t.ui.is_pointer_hidden());
}

#[test]
fn a_menu_and_a_drag_belong_to_where_they_started() {
    let (mut t, area, bar, button) = player();
    log(&mut t, bar, "bar");
    t.hover(button);
    let menu = t.ui.open_popup(button, Rect::new(250.0, 20.0, 50.0, 20.0), PopupMenu::new(["One", "Two"]));
    take(&mut t);
    t.hover(menu);
    assert!(t.ui.is_pointer_over(bar) && t.ui.is_pointer_over(area));
    assert_eq!(take(&mut t), []);
    t.ui.close_popup(menu);
    t.ui.paint();
    assert_eq!(take(&mut t), [("bar", false)], "closing it leaves the pointer somewhere else");

    t.hover(button);
    t.press();
    take(&mut t);
    t.move_to(vec2(390.0, 290.0));
    assert_eq!(take(&mut t), []);
    t.release();
    assert_eq!(take(&mut t), [("bar", false)]);
}

#[test]
fn handlers_end_with_their_node_or_connection() {
    let (mut t, area, bar, button) = player();
    let c = log(&mut t, area, "area");
    log(&mut t, bar, "bar");
    t.hover(button);
    take(&mut t);
    t.ui.disconnect(c);
    t.ui.remove(bar);
    t.move_to(vec2(300.0, 20.0));
    assert_eq!(take(&mut t), []);
}

#[test]
fn a_node_that_moves_under_a_still_pointer_is_noticed() {
    let (mut t, area, ..) = player();
    log(&mut t, area, "area");
    t.move_to(vec2(300.0, 20.0));
    assert_eq!(take(&mut t), []);
    t.ui.props_mut(area).min_size.x = 350.0;
    t.ui.paint();
    assert_eq!(take(&mut t), [("area", true)]);
}
