//! Dialogs: boxes inside the window that block what is behind them.

use std::time::Duration;

use pleach::{prelude::*, testing::Harness};

struct Window {
    t: Harness,
    behind: Handle<Button>,
    field: Handle<LineEdit>,
}

/// A button and a field that fill the window, so a dialog always covers part of them.
fn window() -> Window {
    let mut t = Harness::new(400.0, 300.0);
    t.ui.insert_state(Vec::<String>::new());
    let root = t.ui.root();
    let column = t.ui.add(root, VBoxContainer::new());
    let field = t.ui.add(column, LineEdit::new(""));
    let behind = t.ui.add(column, Button::new("Behind").v_expand(true));
    t.ui.connect(behind, Button::PRESSED, |ui, _| say(ui, "behind"));
    Window { t, behind, field }
}

struct Ask {
    dialog: Handle<PanelContainer>,
    no: Handle<Button>,
    yes: Handle<Button>,
}

fn ask(ui: &mut Ui) -> Ask {
    let dialog = ui.open_dialog(PanelContainer::new());
    let row = ui.add(dialog, HBoxContainer::new());
    let no = ui.add(row, Button::new("Keep"));
    let yes = ui.add(row, Button::new("Delete"));
    ui.connect(yes, Button::PRESSED, move |ui, _| {
        say(ui, "yes");
        ui.close_dialog(dialog);
    });
    Ask { dialog, no, yes }
}

fn say(ui: &mut Ui, what: &str) {
    ui.state_mut::<Vec<String>>().push(what.into());
}

fn said(t: &mut Harness) -> Vec<String> {
    std::mem::take(t.ui.state_mut())
}

#[test]
fn it_sits_in_the_middle_at_its_own_size() {
    let Window { mut t, .. } = window();
    let Ask { dialog, .. } = ask(&mut t.ui);
    let r = t.rect(dialog);
    assert!((r.center() - vec2(200.0, 150.0)).x.abs() < 1.0 && (r.center().y - 150.0).abs() < 1.0, "{r:?}");
    assert!(r.w < 250.0 && r.h < 100.0, "{r:?}");
    t.ui.resize(vec2(100.0, 40.0), 1.0);
    let r = t.rect(dialog);
    assert!(r.x >= 0.0 && r.y >= 0.0 && r.w <= 100.0 && r.h <= 40.0, "{r:?}");
}

#[test]
fn nothing_behind_it_gets_the_mouse() {
    let Window { mut t, behind, .. } = window();
    t.ui.on_pointer_over(behind, |ui, over| say(ui, if over { "over" } else { "away" }));
    let spot = t.rect(behind).pos() + vec2(5.0, 5.0);
    t.move_to(spot);
    assert_eq!(said(&mut t), ["over"]);
    let Ask { dialog, yes, .. } = ask(&mut t.ui);
    t.click_at(spot);
    assert_eq!(said(&mut t), ["away"]);
    assert!(t.ui.contains(dialog), "a click beside it does not close it");
    assert!(!t.ui.is_pointer_over(behind));
    t.click(yes);
    assert_eq!(said(&mut t), ["yes"]);
    assert!(!t.ui.contains(dialog));
    t.click_at(spot);
    assert!(said(&mut t).contains(&"behind".to_owned()));
}

#[test]
fn scrolling_stops_at_the_dialog() {
    let mut t = Harness::new(200.0, 200.0);
    let root = t.ui.root();
    let scroll = t.ui.add(root, ScrollContainer::new());
    t.ui.add(scroll, ColorRect::new(Color::BLACK).min_size((10.0, 900.0)));
    let dialog = t.ui.open_dialog(Button::new("Hi"));
    t.scroll(dialog, 50.0);
    t.move_to(vec2(5.0, 5.0));
    t.ui.input(pleach::Input::Scrolled(vec2(0.0, 50.0)));
    assert_eq!(t.ui[scroll].offset(), 0.0);
}

#[test]
fn focus_starts_on_the_first_widget_and_tab_stays_inside() {
    let Window { mut t, field, .. } = window();
    t.click(field);
    let Ask { no, yes, dialog } = ask(&mut t.ui);
    t.ui.paint();
    assert_eq!(t.ui.focused(), Some(no.id()));
    for expected in [yes, no, yes] {
        t.key(Key::Tab);
        assert_eq!(t.ui.focused(), Some(expected.id()));
    }
    t.key(Key::Enter);
    assert_eq!(said(&mut t), ["yes"]);
    assert!(!t.ui.contains(dialog));
    assert_eq!(t.ui.focused(), Some(field.id()), "focus goes back to where it was");
}

#[test]
fn the_application_can_pick_what_gets_focus() {
    let Window { mut t, .. } = window();
    let Ask { yes, .. } = ask(&mut t.ui);
    t.ui.focus(yes);
    t.ui.paint();
    assert_eq!(t.ui.focused(), Some(yes.id()));
}

#[test]
fn focus_cannot_be_pulled_out() {
    let Window { mut t, behind, field } = window();
    t.click(field);
    let Ask { no, .. } = ask(&mut t.ui);
    t.ui.paint();
    t.ui.focus(behind);
    assert_eq!(t.ui.focused(), Some(no.id()));
    t.key(Key::Escape);
    assert_eq!(t.ui.focused(), Some(behind.id()), "it gets focus once the dialog is gone");
}

#[test]
fn escape_closes_one_thing_at_a_time() {
    let Window { mut t, .. } = window();
    let first = ask(&mut t.ui);
    let second = ask(&mut t.ui);
    t.ui.layout();
    let menu = t.ui.open_popup(second.no, Rect::new(0.0, 0.0, 10.0, 10.0), PopupMenu::new(["a"]));
    t.key(Key::Escape);
    assert!(!t.ui.contains(menu) && t.ui.contains(second.dialog));
    t.key(Key::Escape);
    assert!(!t.ui.contains(second.dialog) && t.ui.contains(first.dialog));
    t.ui.layout();
    assert_eq!(t.ui.focused(), Some(first.no.id()));
    t.key(Key::Escape);
    assert!(!t.ui.has_dialog());
}

#[test]
fn escape_works_without_anything_to_focus() {
    let Window { mut t, .. } = window();
    t.ui.open_dialog(Label::new("Please wait"));
    t.key(Key::Tab);
    t.key(Key::Escape);
    assert!(!t.ui.has_dialog());
}

#[test]
fn only_media_keys_still_run_their_shortcuts() {
    let Window { mut t, .. } = window();
    t.ui.shortcut(Mods::CTRL + Key::Char('f'), |ui| say(ui, "find"));
    t.ui.shortcut(Key::Space, |ui| say(ui, "space"));
    t.ui.shortcut(Key::PlayPause, |ui| say(ui, "play"));
    let Ask { dialog, .. } = ask(&mut t.ui);
    t.key_with(Key::Char('f'), Mods::CTRL);
    t.key(Key::Space);
    t.key(Key::PlayPause);
    assert_eq!(said(&mut t), ["play"]);
    t.ui.close_dialog(dialog);
    t.key_with(Key::Char('f'), Mods::CTRL);
    assert_eq!(said(&mut t), ["find"]);
}

#[test]
fn a_menu_that_opens_a_dialog_goes_away_first() {
    let Window { mut t, behind, .. } = window();
    t.ui.focus(behind);
    let anchor = t.rect(behind);
    let menu = t.ui.open_popup(behind, anchor, PopupMenu::new(["Delete"]));
    t.ui.connect(menu, PopupMenu::ITEM_SELECTED, |ui, _| {
        ask(ui);
    });
    t.key(Key::Down);
    t.key(Key::Enter);
    assert!(t.ui.has_dialog() && !t.ui.contains(menu));
    t.key(Key::Escape);
    assert_eq!(t.ui.focused(), Some(behind.id()));
}

#[test]
fn suggestions_work_inside_and_closing_them_leaves_the_dialog() {
    let Window { mut t, .. } = window();
    let edit = t.ui.open_dialog(LineEdit::new("").min_size((150.0, 0.0)));
    t.ui.connect(edit, LineEdit::TEXT_CHANGED, move |ui, text| {
        ui.close_popups();
        if text == "a" {
            ui.attach_popup(edit, PopupMenu::new(["Apple"]));
        }
    });
    t.type_text("a");
    assert!(t.ui.has_popup() && t.ui.has_dialog());
    t.type_text("b");
    assert!(!t.ui.has_popup() && t.ui.has_dialog());
    assert_eq!(t.ui[edit].get_text(), "ab");
}

#[test]
fn a_popup_that_opens_behind_it_stays_behind() {
    let Window { mut t, field, .. } = window();
    let Ask { no, dialog, .. } = ask(&mut t.ui);
    t.ui.paint();
    let late = t.ui.attach_popup(field, PopupMenu::new(["late"]));
    t.ui.paint();
    assert_eq!(t.ui.focused(), Some(no.id()));
    t.key(Key::Escape);
    assert!(!t.ui.contains(dialog), "Escape goes to the dialog");
    assert!(t.ui.contains(late));
}

#[test]
fn closing_the_lower_of_two_leaves_the_upper_alone() {
    let Window { mut t, field, .. } = window();
    t.click(field);
    let first = ask(&mut t.ui);
    t.ui.paint();
    let second = ask(&mut t.ui);
    t.ui.paint();
    t.ui.close_dialog(first.dialog);
    assert_eq!(t.ui.focused(), Some(second.no.id()));
    t.ui.close_dialog(second.dialog);
    assert_eq!(t.ui.focused(), Some(field.id()));
}

#[test]
fn a_drag_that_was_under_way_can_end() {
    let mut t = Harness::new(300.0, 100.0);
    let root = t.ui.root();
    let slider = t.ui.add(root, HSlider::new(0.0, 100.0, 0.0));
    let start = t.rect(slider).center();
    t.move_to(start);
    t.press();
    t.ui.open_dialog(Label::new("Hi"));
    t.release();
    let value = t.ui[slider].get_value();
    t.move_to(vec2(290.0, 50.0));
    t.advance(Duration::from_millis(20));
    assert_eq!(t.ui[slider].get_value(), value);
}
