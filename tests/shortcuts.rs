//! Keys that work anywhere in the window.

use pleach::{prelude::*, testing::Harness};

#[derive(Default)]
struct Log(Vec<&'static str>);

/// A window with a text field, a button that logs its clicks and a check box.
fn window() -> (Harness, Handle<LineEdit>, Handle<Button>, Handle<CheckBox>) {
    let mut t = Harness::new(300.0, 300.0);
    t.ui.insert_state(Log::default());
    let root = t.ui.root();
    let column = t.ui.add(root, VBoxContainer::new());
    let edit = t.ui.add(column, LineEdit::new(""));
    let button = t.ui.add(column, Button::new("Next"));
    let check = t.ui.add(column, CheckBox::new("Loop"));
    t.ui.connect(button, Button::PRESSED, |ui, _| say(ui, "button"));
    (t, edit, button, check)
}

fn say(ui: &mut Ui, what: &'static str) {
    ui.state_mut::<Log>().0.push(what);
}

fn log(t: &mut Harness, keys: impl Into<Shortcut>, what: &'static str) -> ShortcutId {
    t.ui.shortcut(keys, move |ui| say(ui, what))
}

fn said(t: &mut Harness) -> Vec<&'static str> {
    std::mem::take(&mut t.ui.state_mut::<Log>().0)
}

#[test]
fn it_works_with_nothing_focused_until_it_is_removed() {
    let (mut t, ..) = window();
    let id = log(&mut t, Key::Space, "play");
    assert_eq!(t.ui.focused(), None);
    t.key(Key::Space);
    assert_eq!(said(&mut t), ["play"]);
    t.key(Key::Enter);
    t.ui.remove_shortcut(id);
    t.key(Key::Space);
    assert!(said(&mut t).is_empty());
}

#[test]
fn the_modifiers_have_to_match() {
    let (mut t, ..) = window();
    log(&mut t, Mods::CTRL + Key::Char('f'), "find");
    log(&mut t, Mods::CTRL + Mods::SHIFT + Key::Char('f'), "find all");
    log(&mut t, Mods::ALT + Key::Left, "back");
    t.key(Key::Char('f'));
    t.key(Key::Left);
    assert!(said(&mut t).is_empty());
    t.key_with(Key::Char('f'), Mods::CTRL);
    t.key_with(Key::Char('f'), Mods::CTRL + Mods::SHIFT);
    t.key_with(Key::Left, Mods::ALT);
    assert_eq!(said(&mut t), ["find", "find all", "back"]);
}

#[test]
fn shift_is_ignored_for_symbols_that_may_need_it() {
    let (mut t, ..) = window();
    log(&mut t, Key::Char('?'), "help");
    log(&mut t, Key::Char('n'), "next");
    t.key_with(Key::Char('?'), Mods::SHIFT);
    t.key(Key::Char('?'));
    t.key_with(Key::Char('n'), Mods::SHIFT);
    assert_eq!(said(&mut t), ["help", "help"]);
}

#[test]
fn typing_does_not_set_them_off() {
    let (mut t, edit, ..) = window();
    for key in [Key::Space, Key::Char('n'), Key::Up, Key::Enter, Key::Tab] {
        log(&mut t, key, "plain");
    }
    log(&mut t, Mods::SHIFT + Key::Char('n'), "shift");
    log(&mut t, Mods::CTRL + Key::Char('a'), "taken by the field");
    log(&mut t, Mods::CTRL + Key::Char('f'), "find");
    log(&mut t, Key::F(5), "reload");
    log(&mut t, Key::Escape, "leave");
    log(&mut t, Key::PlayPause, "play");
    t.click(edit);
    t.type_text("n ");
    t.key_with(Key::Char('n'), Mods::SHIFT);
    t.key(Key::Up);
    t.key(Key::Enter);
    t.key_with(Key::Char('a'), Mods::CTRL);
    assert!(said(&mut t).is_empty());
    assert!(t.ui[edit].get_text().starts_with("n "));
    t.key_with(Key::Char('f'), Mods::CTRL);
    t.key(Key::F(5));
    t.key(Key::Escape);
    t.key(Key::PlayPause);
    assert_eq!(said(&mut t), ["find", "reload", "leave", "play"]);
    assert_eq!(t.ui.focused(), Some(edit.id()));
}

#[test]
fn a_field_that_cannot_be_changed_is_not_typed_in() {
    let (mut t, edit, ..) = window();
    log(&mut t, Key::Char('n'), "next");
    t.ui[edit].set_read_only(true);
    t.click(edit);
    t.key(Key::Char('n'));
    assert_eq!(said(&mut t), ["next"]);
}

#[test]
fn space_is_free_again_after_a_mouse_click() {
    let (mut t, _, button, check) = window();
    log(&mut t, Key::Space, "play");
    t.click(button);
    t.click(check);
    assert_eq!(said(&mut t), ["button"]);
    t.key(Key::Space);
    assert_eq!(said(&mut t), ["play"]);
    assert!(t.ui[check].get_on(), "Space did not change it back");
    t.click(button);
    t.key(Key::Space);
    assert_eq!(said(&mut t), ["button", "play"]);
}

#[test]
fn space_still_presses_what_the_keyboard_went_to() {
    let (mut t, _, button, _) = window();
    log(&mut t, Key::Space, "play");
    t.key(Key::Tab);
    t.key(Key::Tab);
    assert_eq!(t.ui.focused(), Some(button.id()));
    t.key(Key::Space);
    assert_eq!(said(&mut t), ["button"]);
}

#[test]
fn space_presses_a_clicked_button_if_nobody_else_wants_it() {
    let (mut t, _, button, _) = window();
    t.click(button);
    t.key(Key::Space);
    assert_eq!(said(&mut t), ["button", "button"]);
}

#[test]
fn the_focused_widget_gets_other_keys_first() {
    let mut t = Harness::new(300.0, 100.0);
    t.ui.insert_state(Log::default());
    let root = t.ui.root();
    let slider = t.ui.add(root, HSlider::new(0.0, 10.0, 5.0));
    log(&mut t, Key::Right, "seek");
    t.key(Key::Right);
    t.ui.focus(slider);
    t.key(Key::Right);
    assert_eq!(said(&mut t), ["seek"]);
    assert!(t.ui[slider].get_value() > 5.0);
}

#[test]
fn an_open_menu_only_lets_media_keys_through() {
    let (mut t, _, button, _) = window();
    log(&mut t, Key::Char('n'), "next");
    log(&mut t, Key::Escape, "leave");
    log(&mut t, Mods::CTRL + Key::Char('f'), "find");
    log(&mut t, Key::NextTrack, "next track");
    t.ui.open_popup(button, Rect::ZERO, PopupMenu::new(["One"]));
    t.key(Key::Char('n'));
    t.key_with(Key::Char('f'), Mods::CTRL);
    t.key(Key::NextTrack);
    t.key(Key::Escape);
    assert_eq!(said(&mut t), ["next track"]);
    assert!(!t.ui.has_popup());
    t.key(Key::Escape);
    assert_eq!(said(&mut t), ["leave"]);
}

#[test]
fn suggestions_take_escape_before_a_shortcut() {
    let (mut t, edit, ..) = window();
    log(&mut t, Key::Escape, "leave");
    log(&mut t, Mods::CTRL + Key::Char('f'), "find");
    t.click(edit);
    t.ui.attach_popup(edit, PopupMenu::new(["One"]));
    t.key_with(Key::Char('f'), Mods::CTRL);
    t.key(Key::Escape);
    assert_eq!(said(&mut t), ["find"]);
    assert!(!t.ui.has_popup());
}

fn held(t: &mut Harness, key: Key) {
    for repeat in [false, true, true] {
        t.ui.input(Input::Key(KeyPress { key, mods: Mods::NONE, text: None, repeat }));
    }
}

#[test]
fn holding_a_key_only_repeats_where_asked() {
    let (mut t, ..) = window();
    log(&mut t, Shortcut::new(Key::Right).repeats(true), "seek");
    log(&mut t, Key::Space, "play");
    held(&mut t, Key::Right);
    held(&mut t, Key::Space);
    assert_eq!(said(&mut t), ["seek", "seek", "seek", "play"]);
}

#[test]
fn holding_space_after_a_click_does_not_reach_the_button() {
    let (mut t, _, button, _) = window();
    log(&mut t, Key::Space, "play");
    t.click(button);
    said(&mut t);
    held(&mut t, Key::Space);
    assert_eq!(said(&mut t), ["play"]);
}

#[test]
fn the_newest_wins_and_they_come_before_tab_and_zoom() {
    let (mut t, ..) = window();
    log(&mut t, Key::Tab, "old");
    let new = log(&mut t, Key::Tab, "new");
    log(&mut t, Mods::CTRL + Key::Char('0'), "zero");
    t.ui.set_zoom(1.5);
    t.key(Key::Tab);
    t.key_with(Key::Char('0'), Mods::CTRL);
    t.ui.remove_shortcut(new);
    t.key(Key::Tab);
    assert_eq!(said(&mut t), ["new", "zero", "old"]);
    assert_eq!((t.ui.focused(), t.ui.zoom()), (None, 1.5));
}

#[test]
fn a_shortcut_can_remove_itself() {
    let (mut t, ..) = window();
    t.ui.insert_state(None::<ShortcutId>);
    let id = t.ui.shortcut(Key::Space, |ui| {
        say(ui, "once");
        let id = ui.state::<Option<ShortcutId>>().expect("set below");
        ui.remove_shortcut(id);
    });
    t.ui.insert_state(Some(id));
    t.key(Key::Space);
    t.key(Key::Space);
    assert_eq!(said(&mut t), ["once"]);
}
