//! Ownership, signals, timers, state and focus.

use std::time::Duration;

use pleach::{prelude::*, testing::Harness};

fn window() -> (Harness, NodeId) {
    let t = Harness::new(400.0, 300.0);
    let root = t.ui.root();
    (t, root)
}

#[test]
fn a_handler_can_change_the_tree_it_was_called_from() {
    let (mut t, root) = window();
    let col = t.ui.add(root, VBoxContainer::new());
    let b = t.ui.add(col, Button::new("Remove me"));
    t.ui.connect(b, Button::PRESSED, move |ui, ()| {
        ui.remove(b);
        ui.add(col, Label::new("Gone").name("after"));
    });
    t.click(b);
    assert!(!t.ui.contains(b));
    let after: Handle<Label> = t.ui.get(col, "after");
    assert_eq!(t.ui[after].get_text(), "Gone");
}

#[test]
fn disconnecting_stops_one_handler_only() {
    let (mut t, root) = window();
    t.ui.insert_state(Vec::<&str>::new());
    let b = t.ui.add(root, Button::new("Go"));
    let first = t.ui.connect(b, Button::PRESSED, |ui, _| ui.state_mut::<Vec<&str>>().push("first"));
    t.ui.connect(b, Button::PRESSED, |ui, _| ui.state_mut::<Vec<&str>>().push("second"));
    t.click(b);
    t.ui.disconnect(first);
    t.click(b);
    assert_eq!(t.ui.state::<Vec<&str>>(), &["first", "second", "second"]);
}

#[test]
fn changing_a_widget_from_code_sends_nothing() {
    let (mut t, root) = window();
    t.ui.insert_state(0u32);
    let s = t.ui.add(root, HSlider::new(0.0, 10.0, 0.0));
    t.ui.connect(s, HSlider::VALUE_CHANGED, |ui, _| *ui.state_mut::<u32>() += 1);
    t.ui[s].set_value(5.0);
    t.advance(Duration::from_millis(50));
    assert_eq!(*t.ui.state::<u32>(), 0);
    t.click(s);
    t.key(Key::Right);
    assert_eq!((*t.ui.state::<u32>(), t.ui[s].get_value()), (1, 6.0));
}

#[test]
fn a_custom_widget_can_define_its_own_signal() {
    struct Pad;
    impl Pad {
        const HIT: Signal<Pad, Vec2> = Signal::new("hit");
    }
    impl Widget for Pad {
        fn event(&mut self, cx: &mut Cx, e: &Event) -> bool {
            if let Event::Press { pos, .. } = e {
                cx.emit(Self::HIT, *pos);
                return true;
            }
            false
        }
    }
    let (mut t, root) = window();
    t.ui.insert_state(Vec2::ZERO);
    let pad = t.ui.add(root, Pad);
    t.ui.connect(pad, Pad::HIT, |ui, p| *ui.state_mut() = p);
    t.click_at(vec2(30.0, 40.0));
    assert_eq!(*t.ui.state::<Vec2>(), vec2(30.0, 40.0));
}

#[test]
fn scene_macro_builds_names_and_settings() {
    let (mut t, root) = window();
    let scene = t.ui.add(
        root,
        scene! {
            VBoxContainer {
                name: "Form", gap: 4.0,
                Label { name: "Title", text: "Hi", variation: "heading" }
                HBoxContainer {
                    align: Align::End,
                    Button { name: "Ok", text: "OK", h_expand: true, stretch_ratio: 2.0, min_size: (90, 30) },
                    SpinBox { name: "Count", value: 1024.0, max: 8192.0 }
                }
                ..["x", "y"].iter().map(|n| scene! { CheckBox { name: *n, text: *n, on: true } }),
                ItemList { name: "List", items: ["a", "b"], selected: 1 }
            }
        },
    );
    let ok: Handle<Button> = t.ui.get(scene, "Ok");
    let p = t.ui.props(ok);
    assert!(p.h_expand && p.stretch_ratio == 2.0 && p.min_size == vec2(90.0, 30.0));
    assert_eq!(t.ui.children(scene).len(), 5);
    let y: Handle<CheckBox> = t.ui.get(scene, "y");
    assert!(t.ui[y].get_on());
    let count: Handle<SpinBox> = t.ui.get(scene, "Count");
    assert_eq!(t.ui[count].get_value(), 1024.0);
    let list: Handle<ItemList> = t.ui.get(scene, "List");
    assert_eq!(t.ui[list].get_selected(), Some(1));
    assert!(t.ui.find(scene, "Nope").is_none());
    assert!(t.ui.cast::<Label>(ok).is_none());
}

#[test]
#[should_panic(expected = "\"Ok\" is not a Label")]
fn asking_for_the_wrong_type_explains_itself() {
    let (mut t, root) = window();
    t.ui.add(root, Button::new("OK").name("Ok"));
    t.ui.get::<Label>(root, "Ok");
}

#[test]
fn tab_walks_through_enabled_widgets_in_order() {
    let (mut t, root) = window();
    let col = t.ui.add(root, VBoxContainer::new());
    let a = t.ui.add(col, Button::new("A"));
    let off = t.ui.add(col, Button::new("Off").disabled(true));
    let group = t.ui.add(col, HBoxContainer::new());
    let b = t.ui.add(group, CheckBox::new("B"));
    let c = t.ui.add(col, LineEdit::new("C"));
    let mut seen = Vec::new();
    for _ in 0..4 {
        t.key(Key::Tab);
        seen.push(t.ui.focused().unwrap());
    }
    assert_eq!(seen, [a.id(), b.id(), c.id(), a.id()]);
    t.key_with(Key::Tab, Mods::SHIFT);
    assert_eq!(t.ui.focused(), Some(c.id()));
    t.ui.set_disabled(group, true);
    t.key_with(Key::Tab, Mods::SHIFT);
    assert_eq!(t.ui.focused(), Some(a.id()));
    assert!(!t.ui.is_enabled(off) && !t.ui.is_enabled(b));
}

#[test]
fn disabled_widgets_ignore_the_pointer() {
    let (mut t, root) = window();
    t.ui.insert_state(0u32);
    let b = t.ui.add(root, Button::new("Go").disabled(true));
    t.ui.connect(b, Button::PRESSED, |ui, _| *ui.state_mut::<u32>() += 1);
    t.click(b);
    assert_eq!(*t.ui.state::<u32>(), 0);
    t.ui.set_disabled(b, false);
    t.click(b);
    assert_eq!(*t.ui.state::<u32>(), 1);
}

#[test]
fn letting_go_outside_cancels_a_click() {
    let (mut t, root) = window();
    t.ui.insert_state(0u32);
    let col = t.ui.add(root, VBoxContainer::new());
    let b = t.ui.add(col, Button::new("Go"));
    t.ui.connect(b, Button::PRESSED, |ui, _| *ui.state_mut::<u32>() += 1);
    let from = t.rect(b).center();
    t.drag(from, vec2(200.0, 250.0));
    assert_eq!(*t.ui.state::<u32>(), 0);
}

#[test]
fn timers_run_once_or_until_told_to_stop() {
    let (mut t, _) = window();
    t.ui.insert_state((0u32, 0u32));
    t.ui.after(Duration::from_millis(100), |ui| ui.state_mut::<(u32, u32)>().0 += 1);
    t.ui.every(Duration::from_millis(50), |ui| {
        let n = &mut ui.state_mut::<(u32, u32)>().1;
        *n += 1;
        *n < 3
    });
    let cancelled = t.ui.after(Duration::from_millis(10), |_| panic!("was cancelled"));
    t.ui.cancel(cancelled);
    t.advance(Duration::from_millis(90));
    assert_eq!(*t.ui.state::<(u32, u32)>(), (0, 1));
    t.advance(Duration::from_secs(1));
    assert_eq!(*t.ui.state::<(u32, u32)>(), (1, 3));
    assert!(t.ui.next_tick().is_none(), "an idle window must not wake up");
}

#[test]
fn state_and_ui_can_be_used_together() {
    let (mut t, root) = window();
    t.ui.insert_state(String::from("saved"));
    let l = t.ui.add(root, Label::new(""));
    t.ui.with_state(|ui, s: &mut String| {
        ui[l].set_text(s.as_str());
        s.push('!');
    });
    assert_eq!((t.ui[l].get_text().as_str(), t.ui.state::<String>().as_str()), ("saved", "saved!"));
}

#[test]
fn only_changes_ask_for_a_redraw() {
    let (mut t, root) = window();
    let col = t.ui.add(root, VBoxContainer::new());
    let l = t.ui.add(col, Label::new("a"));
    let b = t.ui.add(col, Button::new("b"));
    t.ui.paint();
    assert!(!t.ui.needs_redraw());
    t.move_to(vec2(200.0, 250.0));
    t.ui.paint();
    t.move_to(vec2(210.0, 250.0));
    assert!(!t.ui.needs_redraw(), "moving over nothing changes nothing");
    t.hover(b);
    assert!(t.ui.needs_redraw());
    t.ui.paint();
    t.ui[l].set_text("c");
    assert!(t.ui.needs_redraw());
}

#[test]
fn a_theme_can_cover_part_of_the_tree() {
    let (mut t, root) = window();
    let col = t.ui.add(root, VBoxContainer::new());
    let a = t.ui.add(col, Button::new("A"));
    let group = t.ui.add(col, VBoxContainer::new());
    let b = t.ui.add(group, Button::new("B"));
    t.ui.set_theme_for(group, Theme::pebble());
    assert_eq!((t.rect(a).h, t.rect(b).h), (32.0, 38.0));
}

#[test]
fn moving_a_node_changes_its_place() {
    let (mut t, root) = window();
    let row = t.ui.add(root, HBoxContainer::new());
    let ids: Vec<_> = ["a", "b", "c"].map(|n| t.ui.add(row, Button::new(n)).id()).into();
    t.ui.move_to(ids[0], 2);
    assert_eq!(t.ui.children(row), [ids[1], ids[2], ids[0]]);
    t.ui.clear(row);
    assert!(t.ui.children(row).is_empty() && !t.ui.contains(ids[1]));
}

#[test]
fn nodes_out_of_sight_are_not_drawn() {
    struct Tally;
    impl Widget for Tally {
        fn draw(&mut self, cx: &mut Cx, _: &mut Painter) {
            *cx.ui.state_mut::<u32>() += 1;
        }
    }
    let (mut t, root) = window();
    t.ui.insert_state(0u32);
    let scroll = t.ui.add(root, ScrollContainer::new());
    let col = t.ui.add(scroll, VBoxContainer::new().gap(0.0));
    for _ in 0..100 {
        t.ui.add(col, Tally.min_size(vec2(10.0, 50.0)));
    }
    t.ui.paint();
    // Six rows fill the 300 px window. One more on each side is close enough to count.
    let drawn = std::mem::take(t.ui.state_mut::<u32>());
    assert!((6..=8).contains(&drawn), "{drawn}");
    t.scroll(scroll, 1000.0);
    t.ui.paint();
    assert!((6..=8).contains(t.ui.state::<u32>()));
}

#[test]
fn removing_nodes_in_use_leaves_nothing_behind() {
    // With its menu open.
    let (mut t, root) = window();
    let o = t.ui.add(root, OptionButton::new(["One", "Two"]));
    t.click(o);
    assert!(t.ui.has_popup());
    t.ui.remove(o);
    t.ui.paint();
    assert!(!t.ui.has_popup());

    // While it has focus and a blinking caret.
    let e = t.ui.add(root, LineEdit::new("text"));
    t.click(e);
    t.ui.remove(e);
    t.type_text("x");
    t.advance(Duration::from_secs(1));
    t.ui.paint();
    assert_eq!((t.ui.focused(), t.ui.next_tick()), (None, None));

    // While it is being dragged.
    let s = t.ui.add(root, HSlider::new(0.0, 10.0, 5.0));
    t.hover(s);
    t.press();
    t.ui.remove(s);
    t.move_to(vec2(10.0, 10.0));
    t.release();

    // While a button repeats.
    let s = t.ui.add(root, SpinBox::new(0.0, 100.0, 5.0));
    let r = t.rect(s);
    t.move_to(vec2(r.right() - 16.0, r.center().y));
    t.press();
    t.ui.remove(s);
    t.advance(Duration::from_secs(1));
    t.release();

    // While its tooltip shows.
    let b = t.ui.add(root, Button::new("Help").tooltip("Text"));
    t.hover(b);
    t.advance(Duration::from_secs(1));
    t.ui.remove(b);
    t.ui.paint();
    assert!(t.ui.children(root).is_empty());
}

#[test]
fn hiding_or_disabling_a_focused_field_stops_typing() {
    let (mut t, root) = window();
    let col = t.ui.add(root, VBoxContainer::new());
    let (a, b) = (t.ui.add(col, LineEdit::new("")), t.ui.add(col, LineEdit::new("")));
    t.click(a);
    t.ui.hide(a);
    t.type_text("x");
    t.click(b);
    t.ui.set_disabled(col, true);
    t.type_text("y");
    assert_eq!((t.ui[a].get_text(), t.ui[b].get_text()), ("", ""));
}

#[test]
fn empty_and_tiny_interfaces_do_not_panic() {
    for (w, h) in [(0.0, 0.0), (1.0, 1.0), (30.0, 2000.0)] {
        let mut t = Harness::new(w, h);
        let root = t.ui.root();
        let col = t.ui.add(root, VBoxContainer::new());
        t.ui.add(col, TabContainer::new());
        t.ui.add(col, HSplitContainer::new(50.0));
        t.ui.add(col, GridContainer::new(0));
        t.ui.add(col, ScrollContainer::new());
        t.ui.add(col, OptionButton::new([""; 0]));
        t.ui.add(col, ItemList::new([""; 0]));
        t.ui.add(col, HSlider::new(0.0, 0.0, 0.0));
        t.ui.add(col, SpinBox::new(5.0, 1.0, 3.0));
        t.ui.add(col, ProgressBar::new(1.0, 0.0));
        t.ui.add(col, TextEdit::new(""));
        for child in t.ui.children(col).to_vec() {
            t.click(child);
            t.scroll(child, 10.0);
            for k in [Key::Down, Key::End, Key::PageUp, Key::Enter, Key::Escape] {
                t.key(k);
            }
        }
        t.ui.paint();
    }
}

#[test]
fn a_handler_may_clear_everything() {
    let (mut t, root) = window();
    let b = t.ui.add(root, Button::new("Clear"));
    t.ui.connect(b, Button::PRESSED, move |ui, _| ui.clear(root));
    t.click(b);
    t.key(Key::Tab);
    t.key(Key::Enter);
    t.ui.paint();
    assert!(t.ui.children(root).is_empty());
}

#[test]
fn ctrl_plus_minus_and_zero_zoom_the_whole_interface() {
    let (mut t, root) = window();
    let wide = t.ui.add(root, VBoxContainer::new());
    let b = t.ui.add(wide, Button::new("Go"));
    let press = |t: &mut Harness, c: char| t.key_with(Key::Char(c), Mods::CTRL);
    press(&mut t, '+');
    press(&mut t, '=');
    assert_eq!((t.ui.zoom(), t.ui.scale()), (1.25, 1.25));
    // The same window now holds fewer, larger pixels.
    assert_eq!(t.ui.size(), vec2(320.0, 240.0));
    assert_eq!((t.rect(b).w, t.rect(b).h * t.ui.scale()), (320.0, 40.0));
    // Resizing the window or moving it to a sharper screen keeps the zoom.
    t.ui.resize(vec2(800.0, 600.0), 2.0);
    assert_eq!((t.ui.size(), t.ui.scale()), (vec2(640.0, 480.0), 2.5));
    press(&mut t, '-');
    assert_eq!(t.ui.zoom(), 1.1);
    press(&mut t, '0');
    assert_eq!((t.ui.zoom(), t.ui.size()), (1.0, vec2(800.0, 600.0)));
    (0..20).for_each(|_| press(&mut t, '-'));
    assert_eq!(t.ui.zoom(), 0.5);
    (0..20).for_each(|_| press(&mut t, '+'));
    assert_eq!(t.ui.zoom(), 3.0);
    t.ui.set_zoom(1.3);
    press(&mut t, '+');
    assert_eq!(t.ui.zoom(), 1.5, "a zoom between two steps goes on to the next one");
    t.key(Key::Char('-'));
    t.key_with(Key::Char('-'), Mods { alt: true, ..Mods::CTRL });
    assert_eq!(t.ui.zoom(), 1.5);
}

#[test]
fn zooming_works_while_typing_and_types_nothing() {
    let (mut t, root) = window();
    let col = t.ui.add(root, VBoxContainer::new());
    let (line, spin) = (t.ui.add(col, LineEdit::new("a")), t.ui.add(col, SpinBox::new(0.0, 9.0, 5.0)));
    let text = t.ui.add(col, TextEdit::new("b"));
    for (i, field) in [line.id(), spin.id(), text.id()].into_iter().enumerate() {
        t.click(field);
        t.key_with(Key::Char('+'), Mods::CTRL);
        assert_eq!(t.ui.zoom(), [1.1, 1.25, 1.5][i]);
        assert_eq!(t.ui.focused(), Some(field));
    }
    t.key_with(Key::Char('0'), Mods::CTRL);
    assert_eq!((t.ui[line].get_text(), t.ui[spin].get_value(), t.ui[text].get_text()), ("a", 5.0, "b"));
}

#[test]
fn the_pointer_stays_where_it_is_on_screen_while_zooming() {
    let (mut t, root) = window();
    t.ui.insert_state(Vec::<i32>::new());
    let col = t.ui.add(root, VBoxContainer::new().gap(0.0));
    for i in 0..4 {
        let b = t.ui.add(col, Button::new(i.to_string()));
        t.ui.connect(b, Button::PRESSED, move |ui, _| ui.state_mut::<Vec<i32>>().push(i));
    }
    // 70 pixels down is the third button, and after doubling everything the second.
    t.move_to(vec2(50.0, 70.0));
    t.press();
    t.release();
    t.ui.set_zoom(2.0);
    t.press();
    t.release();
    assert_eq!(*t.ui.state::<Vec<i32>>(), [2, 1]);
}

#[test]
fn zooming_closes_menus_and_gives_way_to_widgets_that_use_the_keys() {
    struct Map;
    impl Widget for Map {
        fn event(&mut self, _: &mut Cx, e: &Event) -> bool {
            matches!(e, Event::Press { .. } | Event::Key(KeyPress { key: Key::Char('+'), .. }))
        }
        fn focusable(&self) -> bool {
            true
        }
    }
    let (mut t, root) = window();
    let col = t.ui.add(root, VBoxContainer::new());
    let o = t.ui.add(col, OptionButton::new(["One", "Two"]));
    t.click(o);
    t.key_with(Key::Char('+'), Mods::CTRL);
    assert!(!t.ui.has_popup() && t.ui.zoom() == 1.1);
    let map = t.ui.add(col, Map.min_size(vec2(50.0, 50.0)));
    t.click(map);
    t.key_with(Key::Char('+'), Mods::CTRL);
    assert_eq!(t.ui.zoom(), 1.1);
    t.key_with(Key::Char('-'), Mods::CTRL);
    assert_eq!(t.ui.zoom(), 1.0);
}

#[test]
fn a_node_can_move_to_another_parent_and_keep_everything() {
    let (mut t, root) = window();
    t.ui.insert_state(String::new());
    let row = t.ui.add(root, HBoxContainer::new());
    let left = t.ui.add(row, VBoxContainer::new());
    let right = t.ui.add(row, VBoxContainer::new());
    t.ui.add(right, Label::new("First"));
    let group = t.ui.add(left, VBoxContainer::new());
    let edit = t.ui.add(group, LineEdit::new("a").min_size((80.0, 0.0)));
    t.ui.connect(edit, LineEdit::TEXT_CHANGED, |ui, text| *ui.state_mut::<String>() = text);
    t.click(edit);
    t.key(Key::End);
    let before = t.rect(edit);

    t.ui.reparent(group, right);
    assert!(t.ui.children(left).is_empty());
    assert_eq!(t.ui.parent(group), Some(right.id()));
    assert_eq!(t.ui.children(right).last(), Some(&group.id()));
    assert!(t.rect(edit).y > before.y, "it now sits under the label");
    t.type_text("b");
    assert_eq!(t.ui.state::<String>(), "ab", "focus, caret and connections survive");

    t.ui.move_to(group, 0);
    assert_eq!(t.ui.children(right)[0], group.id());
}

#[test]
fn a_moved_node_follows_its_new_parent() {
    let (mut t, root) = window();
    let row = t.ui.add(root, HBoxContainer::new());
    let (a, b) = (t.ui.add(row, VBoxContainer::new()), t.ui.add(row, VBoxContainer::new()));
    let button = t.ui.add(a, Button::new("Go"));
    t.ui.set_theme_for(b, Theme::brick().control_height(77.0));
    t.ui.set_disabled(b, true);
    t.ui.reparent(button, b);
    assert_eq!(t.ui.theme_of(button).control_height, 77.0);
    assert!(!t.ui.is_enabled(button));
}

#[test]
#[should_panic(expected = "into itself")]
fn a_node_cannot_move_into_its_own_child() {
    let (mut t, root) = window();
    let outer = t.ui.add(root, VBoxContainer::new());
    let inner = t.ui.add(outer, VBoxContainer::new());
    t.ui.reparent(outer, inner);
}

#[test]
#[should_panic(expected = "popup cannot be moved")]
fn an_open_popup_cannot_move_into_the_tree() {
    let (mut t, root) = window();
    let popup = t.ui.open_popup(root, Rect::ZERO, PopupMenu::new(["One"]));
    t.ui.reparent(popup, root);
}
