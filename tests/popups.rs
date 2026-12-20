//! Popups that leave focus in their owner, such as suggestions under a search field.

use pleach::{prelude::*, testing::Harness};

struct Search {
    t: Harness,
    edit: Handle<LineEdit>,
    other: Handle<Button>,
}

/// A search field that suggests fruit, and a button further down.
fn search() -> Search {
    let mut t = Harness::new(400.0, 300.0);
    t.ui.insert_state(Vec::<String>::new());
    let root = t.ui.root();
    let area = t.ui.add(root, Control);
    let edit = t.ui.add(area, LineEdit::new("").min_size((150.0, 0.0)));
    let other = t.ui.add(area, Button::new("Other").anchor(Anchor::BottomRight, 10.0));
    t.ui.connect(edit, LineEdit::TEXT_CHANGED, move |ui, text| {
        let fruit = ["Apple", "Apricot", "Banana"];
        let found = fruit.into_iter().filter(|f| f.to_lowercase().starts_with(&text));
        let menu = ui.attach_popup(edit, PopupMenu::new(found));
        ui.connect(menu, PopupMenu::ITEM_SELECTED, |ui, i| say(ui, format!("picked {i}")));
    });
    t.ui.connect(edit, LineEdit::SUBMITTED, |ui, text| say(ui, format!("submitted {text}")));
    t.ui.connect(other, Button::PRESSED, |ui, _| say(ui, "other".into()));
    t.click(edit);
    Search { t, edit, other }
}

fn say(ui: &mut Ui, what: String) {
    ui.state_mut::<Vec<String>>().push(what);
}

fn said(t: &mut Harness) -> Vec<String> {
    std::mem::take(t.ui.state_mut())
}

#[test]
fn typing_goes_on_while_suggestions_are_open() {
    let Search { mut t, edit, .. } = search();
    t.type_text("ap");
    assert!(t.ui.has_popup());
    assert_eq!(t.ui.focused(), Some(edit.id()));
    t.key(Key::Space);
    t.key(Key::Backspace);
    t.key(Key::Left);
    t.type_text("x");
    assert_eq!(t.ui[edit].get_text(), "axp");
}

#[test]
fn the_keyboard_drives_the_list() {
    let Search { mut t, edit, .. } = search();
    t.type_text("ap");
    t.key(Key::Enter);
    assert_eq!(said(&mut t), ["submitted ap"], "nothing is highlighted yet");
    t.key(Key::Down);
    t.key(Key::Down);
    t.key(Key::Enter);
    assert_eq!(said(&mut t), ["picked 1"]);
    assert!(!t.ui.has_popup());
    assert_eq!(t.ui.focused(), Some(edit.id()));
}

#[test]
fn escape_closes_the_list_and_keeps_the_text() {
    let Search { mut t, edit, .. } = search();
    t.type_text("ap");
    t.key(Key::Escape);
    assert!(!t.ui.has_popup());
    assert_eq!(t.ui[edit].get_text(), "ap");
    t.type_text("r");
    assert_eq!(t.ui[edit].get_text(), "apr");
}

/// The middle of the first suggestion.
fn first_row(t: &mut Harness, edit: Handle<LineEdit>) -> Vec2 {
    let r = t.rect(edit);
    vec2(r.x + 30.0, r.bottom() + 20.0)
}

#[test]
fn clicking_a_suggestion_picks_it_and_keeps_focus() {
    let Search { mut t, edit, .. } = search();
    t.type_text("ap");
    let at = first_row(&mut t, edit);
    t.click_at(at);
    assert_eq!(said(&mut t), ["picked 0"]);
    assert_eq!(t.ui.focused(), Some(edit.id()));
}

#[test]
fn a_click_elsewhere_closes_the_list_and_still_counts() {
    let Search { mut t, other, .. } = search();
    t.type_text("ap");
    t.hover(other);
    assert!(t.ui.is_pointer_over(other), "the rest of the window is not blocked");
    t.click(other);
    assert!(!t.ui.has_popup());
    assert_eq!(said(&mut t), ["other"]);
}

#[test]
fn a_click_in_the_field_moves_the_caret_and_keeps_the_list() {
    let Search { mut t, edit, .. } = search();
    t.type_text("ap");
    let r = t.rect(edit);
    t.click_at(vec2(r.x + 2.0, r.center().y));
    assert!(t.ui.has_popup());
    t.key(Key::Delete);
    assert_eq!(t.ui[edit].get_text(), "p");
}

#[test]
fn it_closes_when_focus_goes_elsewhere_or_the_field_disappears() {
    let Search { mut t, edit, other } = search();
    t.type_text("ap");
    t.key(Key::Tab);
    assert_eq!(t.ui.focused(), Some(other.id()));
    assert!(!t.ui.has_popup());

    t.ui.focus(edit);
    t.type_text("ap");
    t.ui.hide(edit);
    t.ui.paint();
    assert!(!t.ui.has_popup());
}

#[test]
fn a_new_list_replaces_the_old_one() {
    let Search { mut t, edit, .. } = search();
    let first = t.ui.attach_popup(edit, PopupMenu::new(["One"]));
    let second = t.ui.attach_popup(edit, PopupMenu::new(["Two"]));
    assert!(!t.ui.contains(first) && t.ui.contains(second));
}

#[test]
fn new_rows_keep_the_highlighted_one() {
    let Search { mut t, edit, .. } = search();
    let menu = t.ui.attach_popup(edit, PopupMenu::new(["Apple", "Apricot"]).current(1));
    t.ui[menu].set_items(["Almond", "Apple", "Apricot"]);
    assert_eq!(*t.ui[menu].get_current(), Some(2));
    t.ui[menu].set_items(["Almond"]);
    assert_eq!(*t.ui[menu].get_current(), None);
}

#[test]
fn it_follows_its_owner() {
    let Search { mut t, edit, .. } = search();
    let menu = t.ui.attach_popup(edit, PopupMenu::new(["One"]));
    let before = t.rect(menu);
    t.ui.props_mut(edit).anchor_margin = 40.0;
    assert_eq!(t.rect(menu).pos(), before.pos() + vec2(40.0, 40.0));
}

/// Any widget can be attached. This one takes Down but leaves the other keys alone.
#[derive(Default)]
struct Results(Vec<Key>);

impl Widget for Results {
    fn arrange(&mut self, cx: &mut Cx) {
        cx.children().into_iter().for_each(|c| cx.place_in(c, cx.rect().inset(10.0)));
    }

    fn min_size(&mut self, _: &mut Cx) -> Vec2 {
        vec2(200.0, 80.0)
    }

    fn event(&mut self, _: &mut Cx, e: &Event) -> bool {
        match e {
            Event::Key(k) => {
                self.0.push(k.key);
                k.key == Key::Down
            }
            _ => false,
        }
    }

    fn catches_mouse(&self) -> bool {
        false
    }
}

#[test]
fn any_widget_can_be_attached_and_stays_open_when_used() {
    let Search { mut t, edit, .. } = search();
    let results = t.ui.attach_popup(edit, Results::default());
    let add = t.ui.add(results, Button::new("Add"));
    t.ui.connect(add, Button::PRESSED, |ui, _| say(ui, "added".into()));
    t.click(add);
    t.click(add);
    assert_eq!(said(&mut t), ["added", "added"]);
    let r = t.rect(results);
    t.click_at(r.pos() + vec2(3.0, 3.0));
    assert!(t.ui.contains(results), "its edge does not let clicks through");
    assert_eq!(t.ui.focused(), Some(edit.id()));

    t.type_text("z");
    t.ui.close_popups();
    let results = t.ui.attach_popup(edit, Results::default());
    for key in [Key::Down, Key::Home, Key::Enter, Key::Escape] {
        t.key(key);
    }
    assert_eq!(said(&mut t), ["submitted z"], "Enter went on to the field");
    assert!(!t.ui.contains(results), "and Escape closed the list");
}

#[test]
fn the_list_only_gets_the_keys_that_move_in_it() {
    let mut t = Harness::new(400.0, 300.0);
    let root = t.ui.root();
    let edit = t.ui.add(root, LineEdit::new(""));
    t.click(edit);
    let results = t.ui.attach_popup(edit, Results::default());
    for key in [Key::Down, Key::Up, Key::PageDown, Key::PageUp, Key::Enter, Key::Home, Key::Char('a'), Key::Space] {
        t.key(key);
    }
    t.key_with(Key::Down, Mods::CTRL);
    assert_eq!(t.ui[results].0, [Key::Down, Key::Up, Key::PageDown, Key::PageUp, Key::Enter]);
}

#[test]
fn a_menu_opened_from_the_list_leaves_it_open() {
    let Search { mut t, edit, .. } = search();
    let results = t.ui.attach_popup(edit, Results::default());
    let add = t.ui.add(results, Button::new("Add"));
    let at = Rect::new(250.0, 100.0, 10.0, 10.0);
    let menu = t.ui.open_popup(add, at, PopupMenu::new(["Play next"]));
    t.ui.paint();
    assert!(t.ui.contains(results));
    t.key(Key::Escape);
    assert!(!t.ui.contains(menu) && t.ui.contains(results));
    assert_eq!(t.ui.focused(), Some(edit.id()), "focus goes back to the field, not to the button");

    let menu = t.ui.open_popup(add, at, PopupMenu::new(["Play next"]));
    t.click_at(vec2(350.0, 200.0));
    assert!(!t.ui.contains(menu) && t.ui.contains(results), "the first click only closes the menu");
    t.click_at(vec2(350.0, 200.0));
    assert!(!t.ui.contains(results));
}

#[test]
fn an_ordinary_popup_still_takes_focus_and_swallows_the_click_outside() {
    let Search { mut t, other, .. } = search();
    let menu = t.ui.open_popup(other, Rect::ZERO, PopupMenu::new(["One"]));
    assert_eq!(t.ui.focused(), Some(menu.id()));
    t.click(other);
    assert!(!t.ui.has_popup());
    assert!(said(&mut t).is_empty());
}
