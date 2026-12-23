//! The list that only creates the rows that can be seen.

use std::time::Duration;

use pleach::{Input, prelude::*, testing::Harness};

const ROW: f32 = 20.0;

/// What the rows show, and everything that happened.
struct Songs {
    names: Vec<String>,
    built: Vec<usize>,
    log: Vec<String>,
}

type List = Handle<VirtualList>;

fn names(t: &Harness) -> Vec<String> {
    t.ui.state::<Songs>().names.clone()
}

fn log(t: &mut Harness) -> Vec<String> {
    std::mem::take(&mut t.ui.state_mut::<Songs>().log)
}

fn built(t: &mut Harness) -> Vec<usize> {
    t.ui.layout();
    std::mem::take(&mut t.ui.state_mut::<Songs>().built)
}

fn say(ui: &mut Ui, what: String) {
    ui.state_mut::<Songs>().log.push(what);
}

/// A row with a button at its right end. Names in capitals are headings.
fn rows() -> VirtualList {
    VirtualList::new(ROW, |ui, i| {
        let songs = ui.state_mut::<Songs>();
        songs.built.push(i);
        let name = songs.names[i].clone();
        scene! {
            HBoxContainer {
                Label { name: "Name", text: name, ellipsis: true, h_expand: true }
                Button { name: "Like", text: "", min_size: (30, 0) }
            }
        }
    })
    .on_built(|ui, row, _| {
        let like: Handle<Button> = ui.get(row, "Like");
        let name: Handle<Label> = ui.get(row, "Name");
        ui.connect(like, Button::PRESSED, move |ui, _| {
            let text = format!("like {}", ui[name].get_text());
            say(ui, text);
        });
    })
}

fn keyed() -> VirtualList {
    rows().key(|ui, i| ui.state::<Songs>().names[i].bytes().fold(0, |k, b| k * 131 + b as u64))
}

fn listen(t: &mut Harness, list: List) {
    let ui = &mut t.ui;
    ui.connect(list, VirtualList::SELECTION_CHANGED, move |ui, _| {
        let text = format!("selected {:?}", ui[list].get_selected());
        say(ui, text);
    });
    ui.connect(list, VirtualList::ROW_ACTIVATED, |ui, i| say(ui, format!("activated {i}")));
    ui.connect(list, VirtualList::MENU_REQUESTED, |ui, m| say(ui, format!("menu {}", m.row)));
    ui.connect(list, VirtualList::ROWS_MOVED, move |ui, m| {
        m.apply(&mut ui.state_mut::<Songs>().names);
        ui[list].refresh();
        say(ui, format!("moved {:?} to {}", m.rows, m.to));
    });
    ui.connect(list, VirtualList::ROWS_DROPPED, |ui, d| say(ui, format!("dropped {:?} at {}", d.rows, d.to)));
}

/// A list of songs named `s0`, `s1` and so on, ten of which fit in the window.
fn list_of(n: usize, list: VirtualList) -> (Harness, List) {
    let mut t = Harness::new(200.0, 10.0 * ROW);
    t.ui.insert_state(Songs { names: (0..n).map(|i| format!("s{i}")).collect(), built: vec![], log: vec![] });
    let root = t.ui.root();
    let list = t.ui.add(root, list.count(n));
    listen(&mut t, list);
    t.ui.layout();
    (t, list)
}

/// A place in the text of a row, counted from the top of the window.
fn at(row: f32) -> Vec2 {
    vec2(20.0, (row + 0.5) * ROW)
}

fn click_with(t: &mut Harness, row: f32, mods: Mods) {
    t.ui.input(Input::Mods(mods));
    t.click_at(at(row));
    t.ui.input(Input::Mods(Mods::NONE));
}

fn scroll(t: &mut Harness, pixels: f32) {
    t.move_to(at(5.0));
    t.ui.input(Input::Scrolled(vec2(0.0, pixels)));
    t.ui.layout();
}

/// The texts of the rows that exist, from top to bottom.
fn texts(t: &mut Harness, list: List) -> Vec<String> {
    t.ui.layout();
    let rows = t.ui.children(list).to_vec();
    rows.into_iter().map(|r| t.ui[t.ui.get::<Label>(r, "Name")].get_text().clone()).collect()
}

#[test]
fn only_the_rows_in_sight_exist() {
    let (mut t, list) = list_of(10_000, rows());
    assert_eq!(built(&mut t), (0..10).collect::<Vec<_>>());
    scroll(&mut t, ROW / 2.0);
    assert_eq!(built(&mut t), [10], "half a row at both ends");
    assert_eq!(t.ui.children(list).len(), 11);
    scroll(&mut t, ROW);
    assert_eq!((built(&mut t), t.ui.children(list).len()), (vec![11], 11));
    let first = t.ui.children(list)[0];
    assert_eq!(t.ui.rect(first).y, -ROW / 2.0);
    t.ui[list].scroll_to_row(9_999);
    assert_eq!(texts(&mut t, list).last().unwrap(), "s9999");
    assert_eq!(built(&mut t), (9_990..10_000).collect::<Vec<_>>());
    t.ui.paint();
    assert!(!t.ui.needs_redraw());
    assert!(built(&mut t).is_empty());
}

#[test]
fn a_new_size_or_count_is_filled_at_once() {
    let (mut t, list) = list_of(30, rows());
    t.ui.resize(vec2(200.0, 15.0 * ROW), 1.0);
    t.ui.paint();
    assert_eq!(texts(&mut t, list).len(), 15);
    scroll(&mut t, 9999.0);
    t.ui[list].set_count(4);
    assert_eq!(texts(&mut t, list), ["s0", "s1", "s2", "s3"]);
    t.ui[list].set_count(0);
    assert!(texts(&mut t, list).is_empty());
    t.ui.paint();
}

#[test]
fn rows_are_built_again_when_told_so() {
    let (mut t, list) = list_of(30, rows());
    built(&mut t);
    t.ui.state_mut::<Songs>().names[2] = "new".into();
    assert_eq!(texts(&mut t, list)[2], "s2");
    t.ui[list].refresh_row(2);
    t.ui[list].refresh_row(25);
    assert_eq!(texts(&mut t, list)[2], "new");
    assert_eq!(built(&mut t), [2], "rows out of sight are left alone");
    t.ui[list].refresh();
    assert_eq!(built(&mut t).len(), 10);
    t.ui[list].set_count(30);
    assert!(built(&mut t).is_empty(), "the same count is no news");
}

#[test]
fn the_mouse_selects_like_in_a_file_manager() {
    let (mut t, list) = list_of(30, rows());
    t.click_at(at(2.0));
    assert_eq!(log(&mut t), ["selected [2]"]);
    t.click_at(at(2.0));
    assert!(log(&mut t).is_empty());
    click_with(&mut t, 5.0, Mods::SHIFT);
    click_with(&mut t, 3.0, Mods::CTRL);
    click_with(&mut t, 8.0, Mods::CTRL);
    assert_eq!(log(&mut t), ["selected [2, 3, 4, 5]", "selected [2, 4, 5]", "selected [2, 4, 5, 8]"]);
    click_with(&mut t, 7.0, Mods::SHIFT);
    assert_eq!(t.ui[list].get_selected(), [7, 8], "it goes on from the last row clicked");
    t.click_at(at(8.0));
    assert_eq!(t.ui[list].get_selected(), [8], "a plain click on one of several keeps only that");
    assert_eq!(t.ui[list].get_current(), Some(8));
    t.ui[list].set_count(5);
    t.ui.layout();
    log(&mut t);
    t.click_at(at(1.0));
    t.click_at(at(7.0));
    assert_eq!(log(&mut t), ["selected [1]", "selected []"], "a click below the rows selects nothing");
}

#[test]
fn a_double_click_activates_a_row_but_not_through_a_button() {
    let (mut t, _) = list_of(30, rows());
    t.double_click_at(at(3.0));
    assert_eq!(log(&mut t), ["selected [3]", "activated 3"]);
    t.double_click_at(vec2(170.0, 4.5 * ROW));
    assert_eq!(log(&mut t), ["like s4", "like s4"]);
}

#[test]
fn a_right_click_asks_for_a_menu() {
    let (mut t, list) = list_of(30, rows());
    let right = |t: &mut Harness, row: f32| {
        t.move_to(at(row));
        t.ui.input(Input::Pressed(MouseButton::Right));
        t.ui.input(Input::Released(MouseButton::Right));
        log(t)
    };
    assert_eq!(right(&mut t, 4.0), ["selected [4]", "menu 4"]);
    t.ui[list].set_selected([2, 3, 4]);
    t.ui.layout();
    assert_eq!(right(&mut t, 3.0), ["menu 3"], "it is for all of them");
    assert_eq!(right(&mut t, 6.0), ["selected [6]", "menu 6"]);
    t.key(Key::Menu);
    t.key_with(Key::F(10), Mods::SHIFT);
    assert_eq!(log(&mut t), ["menu 6", "menu 6"]);
}

#[test]
fn keys_move_and_select() {
    let (mut t, list) = list_of(100, rows());
    t.ui.focus(list);
    for key in [Key::Down, Key::Down, Key::PageDown, Key::Up, Key::End, Key::Home] {
        t.key(key);
    }
    let picked = [0, 1, 11, 10, 99, 0].map(|i| format!("selected [{i}]"));
    assert_eq!(log(&mut t), picked);
    t.key(Key::End);
    assert_eq!(texts(&mut t, list).last().unwrap(), "s99");
    t.key(Key::Home);
    t.key_with(Key::Down, Mods::SHIFT);
    t.key_with(Key::Down, Mods::SHIFT);
    t.key_with(Key::Up, Mods::SHIFT);
    assert_eq!(t.ui[list].get_selected(), [0, 1]);
    t.key_with(Key::Down, Mods::CTRL);
    t.key_with(Key::Down, Mods::CTRL);
    assert_eq!((t.ui[list].get_selected(), t.ui[list].get_current()), (vec![0, 1], Some(3)));
    t.key_with(Key::Space, Mods::CTRL);
    assert_eq!(t.ui[list].get_selected(), [0, 1, 3]);
    t.key(Key::Enter);
    assert_eq!(log(&mut t).last().unwrap(), "activated 3");
    t.key_with(Key::Char('a'), Mods::CTRL);
    assert_eq!(t.ui[list].get_selected().len(), 100);
    // Space belongs to the application, for example to pause.
    t.ui.shortcut(Key::Space, |ui| say(ui, "pause".into()));
    log(&mut t);
    t.key(Key::Space);
    assert_eq!(log(&mut t), ["pause"]);
}

#[test]
fn tab_reaches_the_buttons_of_the_current_row_only() {
    let (mut t, list) = list_of(30, rows());
    t.key(Key::Tab);
    assert_eq!(t.ui.focused(), Some(list.id()));
    t.key(Key::Down);
    t.key(Key::Down);
    t.key(Key::Tab);
    t.key(Key::Enter);
    assert_eq!(log(&mut t).last().unwrap(), "like s1");
    t.key(Key::Down);
    assert_eq!((t.ui.focused(), t.ui[list].get_current()), (Some(list.id()), Some(2)), "arrows go back to the rows");
    t.key(Key::Tab);
    t.key(Key::Tab);
    assert_eq!(t.ui.focused(), Some(list.id()), "then on to what comes after the list, here itself");
}

#[test]
fn focus_survives_scrolling_and_refreshing() {
    let (mut t, list) = list_of(100, keyed());
    let like = |t: &Harness, row: usize| t.ui.get::<Button>(t.ui.children(list)[row], "Like").id();
    let button = like(&t, 1);
    t.ui.focus(button);
    scroll(&mut t, 50.0 * ROW);
    assert_eq!(t.ui.focused(), Some(button));
    assert_eq!(t.ui.children(list).len(), 11, "its row stays out of sight");
    scroll(&mut t, -50.0 * ROW);
    t.ui.state_mut::<Songs>().names.insert(0, "first".into());
    t.ui[list].set_count(101);
    t.ui.layout();
    assert_eq!(t.ui.focused(), Some(like(&t, 2)), "the same button in the same song");
    t.key(Key::Enter);
    assert_eq!(log(&mut t), ["like s1"]);
    t.ui.state_mut::<Songs>().names.remove(2);
    t.ui[list].set_count(100);
    t.ui.layout();
    assert_eq!(t.ui.focused(), Some(list.id()), "the list, if the row is gone");
}

#[test]
fn refreshing_does_not_interrupt_a_click() {
    let (mut t, list) = list_of(30, rows());
    t.move_to(vec2(170.0, 1.5 * ROW));
    t.press();
    t.ui.state_mut::<Songs>().names[1] = "new".into();
    t.ui[list].refresh();
    t.ui.layout();
    t.release();
    assert_eq!(log(&mut t), ["like s1"]);
    assert_eq!(texts(&mut t, list)[1], "new", "it is refreshed afterwards");
}

#[test]
fn keys_let_the_selection_follow_its_songs() {
    let (mut t, list) = list_of(100, keyed());
    scroll(&mut t, 20.0 * ROW + 5.0);
    t.ui[list].set_selected([22, 24]);
    let place = |t: &mut Harness| {
        let i = texts(t, list).iter().position(|n| n == "s22").unwrap();
        t.ui.rect(t.ui.children(list)[i]).y
    };
    let before = place(&mut t);
    let names = &mut t.ui.state_mut::<Songs>().names;
    names.insert(0, "a".into());
    names.insert(0, "b".into());
    names.retain(|n| n != "s24");
    t.ui[list].set_count(101);
    assert_eq!(place(&mut t), before, "nothing jumps");
    assert_eq!(t.ui[list].get_selected(), [24]);
    assert!(log(&mut t).is_empty(), "code sends no signals");
    // New data and a new selection at once: the selection is meant for the new data.
    t.ui.state_mut::<Songs>().names.reverse();
    t.ui[list].refresh();
    t.ui[list].set_selected([3]);
    t.ui.layout();
    assert_eq!(t.ui[list].get_selected(), [3]);
}

#[test]
fn without_keys_the_selection_stays_where_it_is() {
    let (mut t, list) = list_of(10, rows());
    t.ui[list].set_selected([2, 8]);
    t.ui[list].set_count(5);
    t.ui.layout();
    assert_eq!(t.ui[list].get_selected(), [2]);
}

#[test]
fn fixed_rows_are_headings() {
    let fixed = |list: VirtualList| list.fixed(|ui, i| ui.state::<Songs>().names[i].starts_with(char::is_uppercase));
    let (mut t, list) = list_of(8, fixed(keyed()).reorderable(true));
    for (i, name) in [(0, "NEXT"), (4, "LATER")] {
        t.ui.state_mut::<Songs>().names[i] = name.into();
    }
    t.ui[list].refresh();
    t.ui.layout();
    t.ui.focus(list);
    t.key(Key::Down);
    t.key(Key::Up);
    (0..3).for_each(|_| t.key(Key::Down));
    assert_eq!(log(&mut t), ["selected [1]", "selected [2]", "selected [3]", "selected [5]"]);
    t.key(Key::Up);
    log(&mut t);
    t.double_click_at(at(4.0));
    assert!(log(&mut t).iter().all(|l| !l.contains('4')), "it cannot be picked");
    t.key_with(Key::Char('a'), Mods::CTRL);
    assert_eq!(t.ui[list].get_selected(), [1, 2, 3, 5, 6, 7]);
    // A heading stays, but songs can be dropped right after it, and not above the first.
    t.drag(at(4.0), at(1.0));
    assert_eq!(names(&t)[4], "LATER");
    t.click_at(at(1.0));
    log(&mut t);
    t.drag(at(1.0), at(4.6));
    assert_eq!(log(&mut t), ["moved [1] to 5"]);
    assert_eq!(names(&t), ["NEXT", "s2", "s3", "LATER", "s1", "s5", "s6", "s7"]);
    t.drag(at(2.0), at(-0.4));
    assert_eq!(names(&t)[..3], ["NEXT", "s3", "s2"]);
}

#[test]
fn rows_can_be_dragged_to_another_place() {
    for list in [keyed(), rows()] {
        let (mut t, list) = list_of(8, list.reorderable(true));
        t.drag(at(1.0), at(3.8));
        assert_eq!(log(&mut t), ["selected [1]", "moved [1] to 4"]);
        assert_eq!(names(&t), ["s0", "s2", "s3", "s1", "s4", "s5", "s6", "s7"]);
        t.ui.layout();
        assert_eq!(t.ui[list].get_selected(), [3], "the selection goes along");
        t.ui[list].set_selected([0, 2, 5]);
        t.drag(at(2.0), at(6.6));
        assert_eq!(names(&t), ["s2", "s1", "s4", "s6", "s0", "s3", "s5", "s7"]);
        t.ui.layout();
        assert_eq!(t.ui[list].get_selected(), [4, 5, 6]);
        log(&mut t);
        t.drag(at(5.0), at(4.1));
        t.drag(at(5.0), at(6.9));
        assert!(log(&mut t).is_empty(), "back to where they were");
    }
}

#[test]
fn a_drag_shows_where_the_rows_will_land_and_can_be_called_off() {
    let (mut t, _) = list_of(8, rows().reorderable(true));
    let lines = |t: &mut Harness| {
        let accent = t.ui.theme().palette.accent;
        let list = t.ui.paint();
        let boxes = list.items.iter().filter_map(|i| match i.shape {
            Shape::Box { rect, fill, .. } if fill == accent && rect.w > 100.0 => Some(rect.center().y),
            _ => None,
        });
        boxes.collect::<Vec<_>>()
    };
    t.move_to(at(1.0));
    t.press();
    t.move_to(at(1.1));
    assert!(lines(&mut t).is_empty(), "a click may shake a little");
    t.move_to(at(3.0) + vec2(0.0, 4.0));
    assert_eq!(lines(&mut t), [4.0 * ROW]);
    log(&mut t);
    t.key(Key::Escape);
    assert!(lines(&mut t).is_empty());
    t.move_to(at(5.0));
    t.release();
    assert!(log(&mut t).is_empty());
    t.advance(Duration::from_secs(1));
    t.move_to(at(1.0));
    t.press();
    t.move_to(at(5.0));
    t.ui.input(Input::FocusLost);
    assert!(lines(&mut t).is_empty());
    t.release();
    assert!(log(&mut t).is_empty(), "neither does it land if the window loses focus");
    // Without a setting nothing can be dragged.
    let (mut t, _) = list_of(8, rows());
    t.drag(at(1.0), at(4.0));
    assert_eq!(log(&mut t), ["selected [1]"]);
}

#[test]
fn a_click_that_ends_elsewhere_changes_nothing_more() {
    let (mut t, list) = list_of(8, rows());
    t.ui[list].set_selected([1, 2]);
    t.move_to(at(1.0));
    t.press();
    t.ui.input(Input::FocusLost);
    assert_eq!(t.ui[list].get_selected(), [1, 2]);
}

#[test]
fn holding_rows_at_an_edge_scrolls() {
    let (mut t, list) = list_of(200, rows().reorderable(true));
    t.move_to(at(1.0));
    t.press();
    t.move_to(at(9.4));
    t.advance(Duration::from_secs(1));
    let first = t.ui.state::<Songs>().built.iter().max().copied().unwrap();
    assert!(first > 15, "{first}");
    t.move_to(at(5.0));
    t.advance(Duration::from_millis(50));
    built(&mut t);
    t.advance(Duration::from_secs(1));
    assert!(built(&mut t).is_empty(), "it stops in the middle");
    t.ui.paint();
    assert!(!t.ui.needs_redraw());
    t.release();
    assert!(log(&mut t)[1].starts_with("moved [1]"));
    assert!(t.ui.contains(list));
}

#[test]
fn the_keyboard_moves_rows_too() {
    for list in [keyed(), rows()] {
        let (mut t, list) = list_of(5, list.reorderable(true));
        t.ui[list].set_selected([1, 2]);
        t.ui.focus(list);
        t.key_with(Key::Down, Mods::ALT);
        assert_eq!(names(&t), ["s0", "s3", "s1", "s2", "s4"]);
        t.key_with(Key::Up, Mods::ALT);
        t.key_with(Key::Up, Mods::ALT);
        t.key_with(Key::Up, Mods::ALT);
        assert_eq!(names(&t), ["s1", "s2", "s0", "s3", "s4"]);
        t.ui.layout();
        assert_eq!(t.ui[list].get_selected(), [0, 1]);
    }
}

/// Two lists side by side, each 200 wide. The second one can be given rows.
fn pair(count: usize, second: VirtualList) -> (Harness, List, List) {
    let mut t = Harness::new(400.0, 10.0 * ROW);
    let names = (0..20).map(|i| format!("s{i}")).collect();
    t.ui.insert_state(Songs { names, built: vec![], log: vec![] });
    let root = t.ui.root();
    let row = t.ui.add(root, HBoxContainer::new().gap(0.0));
    let a = t.ui.add(row, rows().count(20).draggable(true).h_expand(true));
    let b = t.ui.add(row, second.count(count).h_expand(true));
    listen(&mut t, a);
    listen(&mut t, b);
    (t, a, b)
}

#[test]
fn rows_can_be_dropped_on_another_list() {
    let right = |row: f32| at(row) + vec2(200.0, 0.0);
    let (mut t, a, b) = pair(3, rows().accepts_rows(true));
    t.ui.connect(b, VirtualList::ROWS_DROPPED, move |_, d| assert_eq!(d.from, a));
    t.ui[a].set_selected([1, 4]);
    t.drag(at(4.0), right(0.9));
    assert_eq!(log(&mut t), ["dropped [1, 4] at 1"]);
    t.drag(at(4.0), right(8.0));
    assert_eq!(log(&mut t), ["dropped [1, 4] at 3"], "below the last row is its end");
    t.drag(at(1.0), at(6.0));
    t.drag(right(1.0), at(5.0));
    assert_eq!(log(&mut t), ["selected [1]"], "only one way, and not within the list");
    let (mut t, ..) = pair(0, rows().accepts_rows(true));
    t.drag(at(4.0), right(5.0));
    assert_eq!(log(&mut t), ["selected [4]", "dropped [4] at 0"], "an empty list takes them as well");
    let (mut t, ..) = pair(3, rows());
    t.drag(at(4.0), right(1.0));
    assert_eq!(log(&mut t), ["selected [4]"], "a list has to say that it wants rows");
}

#[test]
fn a_list_can_vanish_in_the_middle_of_a_drag() {
    for gone in [0, 1] {
        let (mut t, a, b) = pair(3, rows().accepts_rows(true));
        t.move_to(at(1.0));
        t.press();
        t.move_to(vec2(250.0, 30.0));
        t.ui.paint();
        t.ui.remove([a, b][gone]);
        t.ui.paint();
        t.move_to(vec2(260.0, 30.0));
        t.release();
        assert!(log(&mut t).iter().all(|l| !l.contains("dropped")));
    }
}

#[test]
fn a_list_works_as_suggestions_under_a_field() {
    let mut t = Harness::new(300.0, 300.0);
    let names = (0..20).map(|i| format!("s{i}")).collect();
    t.ui.insert_state(Songs { names, built: vec![], log: vec![] });
    let root = t.ui.root();
    let col = t.ui.add(root, VBoxContainer::new());
    let field = t.ui.add(col, LineEdit::new(""));
    let queue = t.ui.add(col, rows().count(2).accepts_rows(true).min_size((0.0, 60.0)));
    listen(&mut t, queue);
    t.ui.move_to(queue, 0);
    t.ui.focus(field);
    let found = t.ui.attach_popup(field, rows().count(20).draggable(true).min_size((0.0, 100.0)));
    listen(&mut t, found);
    t.key(Key::Down);
    t.key(Key::Down);
    t.type_text("x");
    t.key(Key::Enter);
    assert_eq!(log(&mut t), ["selected [0]", "selected [1]", "activated 1"]);
    assert_eq!((t.ui.focused(), t.ui[field].get_text().to_string()), (Some(field.id()), "x".into()));
    // One click is enough to pick here.
    let r = t.rect(found);
    t.click_at(r.pos() + vec2(20.0, 10.0));
    assert_eq!(log(&mut t), ["selected [0]", "activated 0"]);
    // Dragging out of it keeps it open.
    let to = t.rect(queue).pos() + vec2(20.0, 1.0);
    t.drag(r.pos() + vec2(20.0, 35.0), to);
    assert_eq!(log(&mut t), ["selected [1]", "dropped [1] at 0"]);
    assert!(t.ui.contains(found));
}

/// Songs on the left, and on the right five playlists that songs can be dropped onto. Not onto the
/// first, which is a heading.
fn playlists(list: VirtualList) -> (Harness, List, List) {
    let list = list.fixed(|_, i| i == 0).accepts_onto(|_, i| i != 0);
    let (mut t, a, b) = pair(5, list);
    t.ui.connect(b, VirtualList::DROPPED_ONTO, |ui, d| {
        let what = match &d.what {
            Dragged::Rows { rows, .. } => format!("{rows:?}"),
            Dragged::Node { .. } => d.what.value::<String>().unwrap().clone(),
            Dragged::Files(files) => format!("{files:?}"),
        };
        say(ui, format!("{what} onto {}", d.row));
    });
    t.ui.layout();
    (t, a, b)
}

fn right(row: f32) -> Vec2 {
    at(row) + vec2(200.0, 0.0)
}

/// The tops of the rows on the right that show that something would land on them.
fn lit_rows(t: &mut Harness) -> Vec<f32> {
    let accent = t.ui.theme().palette.accent;
    let list = t.ui.paint();
    let boxes = list.items.iter().filter_map(|i| match i.shape {
        Shape::Box { rect, border, .. } if border == accent && rect.x >= 200.0 => Some(rect.y),
        _ => None,
    });
    boxes.collect()
}

/// The letters that are drawn last, on top of everything.
fn label_at_pointer(t: &mut Harness, width: f32) -> bool {
    let pointer = right(2.0);
    let list = t.ui.paint();
    let last = list.items.last().unwrap();
    matches!(&last.shape, Shape::Text { pos, .. } if pos.x > pointer.x && pos.x < pointer.x + width)
}

#[test]
fn songs_can_be_dropped_onto_a_playlist() {
    let (mut t, a, b) = playlists(rows());
    t.ui[a].set_selected([1, 4]);
    t.drag(at(4.0), right(2.4));
    assert_eq!(log(&mut t), ["[1, 4] onto 2"]);
    t.drag(at(4.0), right(0.0));
    t.drag(at(4.0), right(8.0));
    assert!(log(&mut t).is_empty(), "not onto a heading, nor below the last one");
    t.ui[a].set_draggable(false);
    t.drag(at(4.0), right(2.0));
    assert!(log(&mut t).iter().all(|l| !l.contains("onto")));
    assert!(t.ui[b].get_selected().is_empty());
}

#[test]
fn files_from_another_program_can_be_dropped_onto_a_playlist() {
    let (mut t, a, b) = playlists(rows().accepts_files(true));
    t.ui.insert_state(Vec::<FileDrop>::new());
    t.ui.on_file_drop(|ui, drop| ui.state_mut::<Vec<FileDrop>>().push(drop.clone()));
    let heard = |t: &mut Harness| std::mem::take(t.ui.state_mut::<Vec<FileDrop>>());
    let lit = |t: &mut Harness, row: f32| lit_rows(t) == [row * ROW];
    let hovered = FileDrop::Hovered(vec!["/a".into()]);
    t.hover_files_at(at(2.0), ["/a"]);
    assert!(lit_rows(&mut t).is_empty());
    // Nothing else ends it, and it is noticed when it moves on.
    t.lose_focus();
    t.key(Key::Escape);
    t.ui.input(Input::FilesAt(right(2.4)));
    assert!(lit(&mut t, 2.0));
    t.drop_files_at(right(3.0), ["/a"]);
    assert_eq!(log(&mut t), [r#"["/a"] onto 3"#]);
    assert_eq!(heard(&mut t), [hovered.clone(), FileDrop::Left]);
    assert!(lit_rows(&mut t).is_empty());
    // Anywhere else, and on headings, it is as if there was no list.
    for place in [right(0.0), right(8.0), at(2.0)] {
        t.hover_files_at(place, ["/a"]);
        t.drop_files_at(place, ["/a"]);
        assert_eq!(heard(&mut t), [hovered.clone(), FileDrop::Dropped(vec!["/a".into()])]);
    }
    t.hover_files_at(right(2.0), ["/a"]);
    t.leave_files();
    assert!(lit_rows(&mut t).is_empty());
    heard(&mut t);
    // A list that was not asked to, a dialog in front, or a place that is not known.
    t.ui[b].set_accepts_files(false);
    t.drop_files_at(right(2.0), ["/a"]);
    t.ui[b].set_accepts_files(true);
    t.leave_files();
    t.hover_files(["/a"]);
    t.drop_files(["/a"]);
    t.ui.open_dialog(Label::new("Settings"));
    t.hover_files_at(right(2.0), ["/a"]);
    t.drop_files_at(right(2.0), ["/a"]);
    assert_eq!(heard(&mut t).iter().filter(|d| matches!(d, FileDrop::Dropped(_))).count(), 3);
    assert!(log(&mut t).is_empty());
    assert!(t.ui[a].get_selected().is_empty());
}

#[test]
fn playlists_can_still_be_put_in_order() {
    let (mut t, ..) = playlists(rows().reorderable(true).draggable(true));
    t.drag(right(1.0), right(3.0));
    assert_eq!(log(&mut t), ["selected [1]", "moved [1] to 4"], "never onto each other");
}

#[test]
fn a_row_can_take_songs_and_have_others_next_to_it() {
    let (mut t, ..) = playlists(rows().accepts_rows(true));
    t.drag(at(4.0), right(2.0));
    t.drag(at(4.0), right(2.4));
    t.drag(at(4.0), right(1.6));
    assert_eq!(log(&mut t), ["selected [4]", "[4] onto 2", "dropped [4] at 3", "dropped [4] at 2"]);
}

#[test]
fn the_playlist_under_the_pointer_lights_up() {
    let (mut t, ..) = playlists(rows());
    t.move_to(at(4.0));
    t.press();
    t.move_to(right(2.0));
    assert_eq!(lit_rows(&mut t), [2.0 * ROW]);
    t.move_to(right(0.0));
    assert!(lit_rows(&mut t).is_empty());
    t.move_to(right(3.0));
    t.key(Key::Escape);
    assert!(lit_rows(&mut t).is_empty());
    t.release();
    assert!(log(&mut t).iter().all(|l| !l.contains("onto")));
}

#[test]
fn a_long_list_of_playlists_scrolls_while_songs_are_held_over_it() {
    let (mut t, _, b) = playlists(rows());
    t.ui[b].set_count(20);
    t.move_to(at(4.0));
    t.press();
    t.move_to(right(9.3));
    t.advance(Duration::from_secs(1));
    t.release();
    let last = log(&mut t).pop().unwrap();
    assert!(["[4] onto 18", "[4] onto 19"].contains(&last.as_str()), "{last}");
}

#[test]
fn a_label_can_follow_the_pointer() {
    let (mut t, a, _) = playlists(rows());
    let hold = |t: &mut Harness| {
        t.advance(Duration::from_secs(1));
        t.move_to(at(4.0));
        t.press();
        t.move_to(right(2.0));
    };
    hold(&mut t);
    assert!(!label_at_pointer(&mut t, 60.0), "only if the application wants one");
    t.release();
    t.ui[a].set_drag_label(|ui, rows| format!("{} and {} more", ui.state::<Songs>().names[rows[0]], rows.len() - 1));
    hold(&mut t);
    assert!(label_at_pointer(&mut t, 60.0));
    t.release();
    assert!(!label_at_pointer(&mut t, 60.0));
}

#[test]
fn any_node_can_be_dragged_onto_a_playlist() {
    let (mut t, a, _) = playlists(rows());
    let row = t.ui.parent(a).unwrap();
    t.ui.remove(a);
    // A card with a button and a slider in it, as wide as the list was.
    let card = t.ui.add(
        row,
        scene! {
            VBoxContainer {
                h_expand: true,
                Label { text: "The song that plays", min_size: (0, 40) }
                Button { name: "Play", text: "Play" }
                HSlider { name: "Position" }
            }
        },
    );
    t.ui.move_to(card, 0);
    t.ui.set_draggable(card, "Now playing", String::from("song 7"));
    let play: Handle<Button> = t.ui.get(card, "Play");
    t.ui.connect(play, Button::PRESSED, |ui, _| say(ui, "play".into()));
    t.drag(at(0.5), right(2.0));
    assert_eq!(log(&mut t), ["song 7 onto 2"]);
    t.move_to(at(0.5));
    t.press();
    t.move_to(right(2.0));
    assert!(label_at_pointer(&mut t, 60.0));
    t.release();
    log(&mut t);
    // What is in the card keeps its own use of the mouse.
    let slider = t.rect(t.ui.find(card, "Position").unwrap()).center();
    t.drag(slider, right(2.0));
    t.click(play);
    assert_eq!(log(&mut t), ["play"]);
    // A button can be dragged itself, which is then no click.
    t.ui.clear_draggable(card);
    t.drag(at(0.5), right(2.0));
    assert!(log(&mut t).is_empty());
    t.ui.set_draggable(play, "", String::from("button"));
    t.click(play);
    let from = t.rect(play).center();
    t.drag(from, right(3.0));
    assert_eq!(log(&mut t), ["play", "button onto 3"]);
    // Gone in the middle of it.
    t.advance(Duration::from_secs(1));
    t.move_to(from);
    t.press();
    t.move_to(right(3.0));
    t.ui.remove(play);
    t.release();
    assert!(log(&mut t).is_empty());
}
