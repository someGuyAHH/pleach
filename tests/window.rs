//! What an interface asks of its window: fullscreen, the pointer, focus, files dropped on it and closing.

use std::time::Duration;

use pleach::{prelude::*, testing::Harness};

fn window() -> Harness {
    Harness::new(400.0, 300.0)
}

#[test]
fn fullscreen_can_be_switched_and_asked_for() {
    let mut t = window();
    assert!(!t.ui.is_fullscreen());
    t.ui.set_fullscreen(true);
    assert!(t.ui.is_fullscreen());
    t.ui.set_fullscreen(false);
    assert!(!t.ui.is_fullscreen());
}

#[test]
fn a_hidden_pointer_comes_back_when_it_moves() {
    let mut t = window();
    t.move_to(vec2(10.0, 10.0));
    t.ui.hide_pointer();
    assert!(t.ui.is_pointer_hidden());
    t.advance(Duration::from_secs(5));
    // Some window systems repeat the last position without any movement.
    t.move_to(vec2(10.0, 10.0));
    assert!(t.ui.is_pointer_hidden());
    t.move_to(vec2(11.0, 10.0));
    assert!(!t.ui.is_pointer_hidden());
}

#[test]
fn a_hidden_pointer_comes_back_when_pressed() {
    let mut t = window();
    t.move_to(vec2(10.0, 10.0));
    t.ui.hide_pointer();
    t.press();
    assert!(!t.ui.is_pointer_hidden());
}

#[test]
fn a_hidden_pointer_takes_its_tooltip_along() {
    let mut t = window();
    let root = t.ui.root();
    let button = t.ui.add(root, Button::new("Play").tooltip("Starts the film"));
    t.hover(button);
    t.advance(Duration::from_secs(1));
    let with_tooltip = t.ui.paint().items.len();
    t.ui.hide_pointer();
    assert!(t.ui.needs_redraw());
    let without = t.ui.paint().items.len();
    assert!(without < with_tooltip);
    t.advance(Duration::from_secs(1));
    assert_eq!(t.ui.paint().items.len(), without, "it stays away while the pointer is hidden");
}

#[test]
fn closing_without_a_hook_just_closes() {
    assert!(window().ui.request_close());
}

#[test]
fn the_hook_can_keep_the_window_open() {
    let mut t = window();
    t.ui.insert_state(0);
    t.ui.before_close(|ui| {
        *ui.state_mut::<i32>() += 1;
        *ui.state::<i32>() == 2
    });
    assert!(!t.ui.request_close());
    assert!(t.ui.request_close());
    assert_eq!(*t.ui.state::<i32>(), 2);
}

#[test]
fn quitting_runs_the_hook_but_cannot_be_stopped() {
    let mut t = window();
    t.ui.insert_state(0);
    t.ui.before_close(|ui| {
        *ui.state_mut::<i32>() += 1;
        false
    });
    t.ui.quit();
    assert!(t.ui.request_close());
    assert!(t.ui.request_close(), "asking again does not run it twice");
    assert_eq!(*t.ui.state::<i32>(), 1);
}

#[test]
fn a_hook_can_replace_itself() {
    let mut t = window();
    t.ui.before_close(|ui| {
        ui.before_close(|_| true);
        false
    });
    assert!(!t.ui.request_close());
    assert!(t.ui.request_close());
}

#[test]
fn signals_sent_by_the_hook_are_handled_before_the_window_closes() {
    let mut t = window();
    t.ui.insert_state(false);
    let root = t.ui.root();
    let button = t.ui.add(root, Button::new("Save"));
    t.ui.connect(button, Button::PRESSED, |ui, _| *ui.state_mut::<bool>() = true);
    t.ui.before_close(move |ui| {
        ui.emit(button, Button::PRESSED, ());
        true
    });
    assert!(t.ui.request_close());
    assert!(*t.ui.state::<bool>());
}

const REST: Duration = Duration::from_secs(2);
const ALMOST: Duration = Duration::from_millis(1900);

#[test]
fn a_resting_pointer_hides_every_time() {
    let mut t = window();
    t.ui.hide_pointer_after(REST);
    for x in [10.0, 20.0, 30.0] {
        t.move_to(vec2(x, 10.0));
        t.advance(ALMOST);
        assert!(!t.ui.is_pointer_hidden());
        t.move_to(vec2(x + 1.0, 10.0));
        t.advance(ALMOST);
        assert!(!t.ui.is_pointer_hidden(), "moving starts the wait again");
        t.advance(REST);
        assert!(t.ui.is_pointer_hidden());
    }
    t.ui.hide_pointer_after(None);
    t.move_to(vec2(40.0, 10.0));
    t.advance(REST * 2);
    assert!(!t.ui.is_pointer_hidden());
}

#[test]
fn turning_it_on_waits_in_full() {
    let mut t = window();
    t.move_to(vec2(10.0, 10.0));
    t.advance(REST * 2);
    t.ui.hide_pointer_after(REST);
    t.advance(ALMOST);
    assert!(!t.ui.is_pointer_hidden());
    t.advance(REST);
    assert!(t.ui.is_pointer_hidden());
}

#[test]
fn a_pointer_does_not_hide_while_it_holds_something() {
    let mut t = window();
    let root = t.ui.root();
    let button = t.ui.add(root, Button::new("Hold me"));
    t.ui.hide_pointer_after(REST);
    t.hover(button);
    t.press();
    t.advance(REST * 2);
    assert!(!t.ui.is_pointer_hidden());
    t.release();
    t.advance(ALMOST);
    assert!(!t.ui.is_pointer_hidden());
    t.advance(REST);
    assert!(t.ui.is_pointer_hidden());
}

#[test]
fn waiting_for_the_pointer_needs_one_timer_and_then_none() {
    let mut t = window();
    t.ui.hide_pointer_after(REST);
    assert_eq!(t.ui.next_tick(), None, "the pointer is not in the window");
    t.move_to(vec2(10.0, 10.0));
    assert!(t.ui.next_tick().is_some());
    t.advance(REST);
    assert!(t.ui.is_pointer_hidden());
    assert_eq!(t.ui.next_tick(), None);
}

#[test]
fn a_minimised_window_is_told_about_and_not_drawn() {
    let mut t = window();
    t.ui.insert_state(Vec::<bool>::new());
    let root = t.ui.root();
    let label = t.ui.add(root, Label::new(""));
    t.ui.on_minimized(|ui, minimized| ui.state_mut::<Vec<bool>>().push(minimized));
    t.ui.paint();
    for _ in 0..2 {
        t.ui.input(Input::Minimized(true));
    }
    assert!(t.ui.is_minimized());
    t.ui[label].set_text("changed");
    assert!(!t.ui.needs_redraw());
    t.ui.input(Input::Minimized(false));
    assert!(!t.ui.is_minimized() && t.ui.needs_redraw());
    assert_eq!(t.ui.state::<Vec<bool>>(), &[true, false]);
}

#[test]
fn animations_do_not_wait_for_a_minimised_window() {
    let mut t = window();
    t.ui.set_motion(true);
    t.ui.insert_state(Vec::<&'static str>::new());
    let root = t.ui.root();
    let button = t.ui.add(root, Button::new(""));
    let gone = Look { opacity: 0.0, ..Look::default() };
    let say = |what| move |ui: &mut Ui| ui.state_mut::<Vec<&'static str>>().push(what);
    t.ui.tween(button, Tween::new(gone, Duration::from_secs(1)).then(say("before")));
    t.ui.input(Input::Minimized(true));
    t.ui.tween(button, Tween::new(Look::default(), Duration::from_secs(1)).then(say("during")));
    t.advance(Duration::from_millis(10));
    assert_eq!(t.ui.state::<Vec<&'static str>>(), &["before", "during"]);
    assert_eq!(t.ui.look(button), Look::default());
    assert!(t.ui.motion(), "the setting itself stays");
}

#[test]
fn the_frame_clock_stands_still_while_minimised() {
    let mut t = window();
    t.ui.insert_state(Vec::<Duration>::new());
    t.ui.on_frame(|ui, passed| {
        ui.state_mut::<Vec<Duration>>().push(passed);
        true
    });
    t.ui.paint();
    t.ui.input(Input::Minimized(true));
    t.advance(Duration::from_secs(1));
    t.ui.input(Input::Minimized(false));
    t.ui.paint();
    assert_eq!(t.ui.state::<Vec<Duration>>(), &[Duration::ZERO; 2], "the time away is not counted");
}

/// Keeps what `on_focus` says as the state of the [`Ui`].
fn record_focus(t: &mut Harness) {
    t.ui.insert_state(Vec::<bool>::new());
    t.ui.on_focus(|ui, focus| ui.state_mut::<Vec<bool>>().push(focus));
}

#[test]
fn losing_and_getting_the_focus_is_told_once_each() {
    let mut t = window();
    record_focus(&mut t);
    for _ in 0..2 {
        t.gain_focus();
        t.gain_focus();
        t.lose_focus();
        t.lose_focus();
    }
    assert_eq!(t.ui.state::<Vec<bool>>(), &[true, false, true, false]);
}

#[test]
fn the_first_word_on_the_focus_counts_either_way() {
    for focus in [true, false] {
        let mut t = window();
        record_focus(&mut t);
        if focus {
            t.gain_focus()
        } else {
            t.lose_focus()
        }
        assert_eq!(t.ui.state::<Vec<bool>>(), &[focus]);
    }
}

#[test]
fn a_drag_has_ended_when_the_focus_handler_runs() {
    let mut t = window();
    t.ui.insert_state(Vec::<bool>::new());
    let root = t.ui.root();
    let slider = t.ui.add(root, HSlider::new(0.0, 100.0, 50.0));
    t.ui.on_focus(move |ui, _| {
        let dragging = ui[slider].is_dragging();
        ui.state_mut::<Vec<bool>>().push(dragging);
    });
    t.hover(slider);
    t.press();
    assert!(t.ui[slider].is_dragging());
    t.lose_focus();
    assert!(!t.ui[slider].is_dragging());
    assert_eq!(t.ui.state::<Vec<bool>>(), &[false]);
}

#[test]
fn what_a_focus_handler_changes_shows_in_the_next_frame() {
    let mut t = window();
    let root = t.ui.root();
    let label = t.ui.add(root, Label::new(""));
    t.ui.on_focus(move |ui, focus| ui[label].set_text(if focus { "" } else { "Paused" }));
    let empty = t.ui.paint().items.len();
    assert!(!t.ui.needs_redraw());
    t.lose_focus();
    assert!(t.ui.needs_redraw());
    assert!(t.ui.paint().items.len() > empty);
    t.gain_focus();
    assert!(t.ui.needs_redraw());
    assert_eq!(t.ui.paint().items.len(), empty);
}

#[test]
fn a_focus_handler_can_replace_itself() {
    let mut t = window();
    t.ui.insert_state(Vec::<&'static str>::new());
    t.ui.on_focus(|ui, _| {
        ui.state_mut::<Vec<&'static str>>().push("first");
        ui.on_focus(|ui, _| ui.state_mut::<Vec<&'static str>>().push("second"));
    });
    t.lose_focus();
    t.gain_focus();
    t.lose_focus();
    assert_eq!(t.ui.state::<Vec<&'static str>>(), &["first", "second", "second"]);
}

/// Keeps what `on_file_drop` says as the state of the [`Ui`].
fn record_files(t: &mut Harness) {
    t.ui.insert_state(Vec::<FileDrop>::new());
    t.ui.on_file_drop(|ui, drop| ui.state_mut::<Vec<FileDrop>>().push(drop.clone()));
}

fn heard(t: &Harness) -> &[FileDrop] {
    t.ui.state::<Vec<FileDrop>>()
}

#[test]
fn files_are_held_over_the_window_and_dropped_in_order() {
    let mut t = window();
    record_files(&mut t);
    let files = vec!["/z.flac".into(), "/a folder".into()];
    t.hover_files(["/z.flac", "/a folder"]);
    t.leave_files();
    t.hover_files(&files);
    t.drop_files(files.clone());
    let hovered = FileDrop::Hovered(files.clone());
    assert_eq!(heard(&t), &[hovered.clone(), FileDrop::Left, hovered, FileDrop::Dropped(files)]);
}

#[test]
fn files_arrive_without_a_handler_focus_or_a_free_window() {
    let mut t = window();
    t.drop_files(["/nobody listens"]);
    record_files(&mut t);
    t.ui.input(Input::FocusLost);
    t.ui.open_dialog(Label::new("Settings"));
    t.drop_files(["/a"]);
    assert_eq!(heard(&t), &[FileDrop::Dropped(vec!["/a".into()])]);
}

#[cfg(unix)]
#[test]
fn names_of_files_need_not_be_utf_8() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let mut t = window();
    record_files(&mut t);
    let name = OsStr::from_bytes(b"/caf\xe9.flac");
    t.drop_files([name]);
    assert_eq!(heard(&t), &[FileDrop::Dropped(vec![name.into()])]);
}

#[test]
fn a_file_handler_can_change_the_interface_and_replace_itself() {
    let mut t = window();
    t.ui.insert_state(Vec::<&'static str>::new());
    let root = t.ui.root();
    let button = t.ui.add(root, Button::new("Add"));
    t.ui.connect(button, Button::PRESSED, |ui, _| ui.state_mut::<Vec<&'static str>>().push("signal"));
    t.ui.on_file_drop(move |ui, _| {
        ui.state_mut::<Vec<&'static str>>().push("first");
        ui.emit(button, Button::PRESSED, ());
        // A drop inside a drop does not run the handler inside itself.
        ui.input(Input::FileDrop(FileDrop::Left));
        ui.on_file_drop(move |ui, _| {
            ui.state_mut::<Vec<&'static str>>().push("second");
            ui.remove(button);
        });
    });
    t.drop_files(["/a"]);
    assert_eq!(t.ui.state::<Vec<&'static str>>(), &["first", "signal"]);
    t.drop_files(["/b"]);
    t.drop_files(["/c"]);
    assert_eq!(t.ui.state::<Vec<&'static str>>(), &["first", "signal", "second", "second"]);
}
