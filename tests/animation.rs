//! Looks, tweens and the frame clock, without drawing.

use std::{cell::RefCell, rc::Rc, time::Duration};

use pleach::{prelude::*, testing::Harness};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn faded() -> Look {
    Look { opacity: 0.0, ..Look::default() }
}

/// A 100 by 100 button in the top left corner of a 400 by 300 window, with motion on.
fn stage() -> (Harness, Handle<Button>) {
    let mut t = Harness::new(400.0, 300.0);
    t.ui.set_motion(true);
    t.ui.insert_state(Vec::<&'static str>::new());
    let root = t.ui.root();
    let area = t.ui.add(root, Control);
    let b = t.ui.add(area, Button::new("").min_size((100.0, 100.0)));
    t.ui.connect(b, Button::PRESSED, |ui, _| say(ui, "pressed"));
    t.ui.paint();
    (t, b)
}

fn say(ui: &mut Ui, what: &'static str) {
    ui.state_mut::<Vec<&'static str>>().push(what);
}

fn said(t: &mut Harness) -> Vec<&'static str> {
    std::mem::take(t.ui.state_mut())
}

#[test]
fn a_tween_moves_from_the_current_look_to_the_new_one() {
    let (mut t, b) = stage();
    t.ui.tween(b, Tween::new(faded(), ms(200)).ease(Ease::Linear).then(|ui| say(ui, "done")));
    t.advance(ms(10));
    assert_eq!(t.ui.look(b).opacity, 1.0, "the first frame still shows the start");
    t.advance(ms(100));
    assert!((t.ui.look(b).opacity - 0.5).abs() < 0.01);
    assert!(said(&mut t).is_empty());
    t.advance(ms(100));
    assert_eq!(t.ui.look(b), faded());
    assert_eq!(said(&mut t), ["done"]);
}

#[test]
fn easing_out_starts_fast_and_ends_exactly() {
    for ease in [Ease::Linear, Ease::In, Ease::Out, Ease::InOut] {
        assert_eq!((ease.at(0.0), ease.at(1.0)), (0.0, 1.0));
        assert!((0..100).all(|i| ease.at(i as f32 / 100.0) <= ease.at((i + 1) as f32 / 100.0)));
    }
    assert!(Ease::Out.at(0.25) > 0.5 && Ease::In.at(0.75) < 0.5);
    assert_eq!(Ease::InOut.at(0.5), 0.5);
}

#[test]
fn it_goes_idle_once_nothing_moves() {
    let (mut t, b) = stage();
    assert!(!t.ui.needs_redraw());
    t.ui.tween(b, Tween::new(faded(), ms(100)));
    assert!(t.ui.needs_redraw());
    t.advance(ms(50));
    assert!(t.ui.needs_redraw(), "the next frame is asked for");
    t.advance(ms(100));
    assert!(!t.ui.needs_redraw());
    assert_eq!(t.ui.next_tick(), None);
}

#[test]
fn a_new_tween_replaces_the_old_one_where_it_is() {
    let (mut t, b) = stage();
    t.ui.tween(b, Tween::new(faded(), ms(200)).ease(Ease::Linear).then(|ui| say(ui, "first")));
    t.advance(ms(110));
    t.ui.tween(b, Tween::new(Look::default(), ms(200)).ease(Ease::Linear).then(|ui| say(ui, "second")));
    t.advance(ms(10));
    assert!((t.ui.look(b).opacity - 0.5).abs() < 0.01, "no jump");
    t.advance(ms(300));
    assert_eq!((t.ui.look(b), said(&mut t)), (Look::default(), vec!["second"]));

    t.ui.tween(b, Tween::new(faded(), ms(200)).then(|ui| say(ui, "dropped")));
    t.ui.set_look(b, Look::default());
    t.advance(ms(300));
    assert_eq!((t.ui.look(b), said(&mut t)), (Look::default(), vec![]));
}

#[test]
fn without_motion_tweens_jump_to_their_end() {
    let (mut t, b) = stage();
    t.ui.tween(b, Tween::new(faded(), ms(500)).then(|ui| say(ui, "running")));
    t.ui.set_motion(false);
    t.advance(ms(10));
    assert_eq!((t.ui.look(b), said(&mut t)), (faded(), vec!["running"]));
    t.ui.tween(b, Tween::new(Look::default(), ms(500)).then(|ui| say(ui, "new")));
    assert_eq!(t.ui.look(b), Look::default());
    t.advance(ms(10));
    assert_eq!(said(&mut t), ["new"]);
    assert!(!t.ui.motion());
}

#[test]
fn what_follows_may_remove_the_node_and_removal_stops_a_tween() {
    let (mut t, b) = stage();
    t.ui.tween(b, Tween::new(faded(), ms(50)).then(move |ui| ui.remove(b)));
    t.advance(ms(100));
    assert!(!t.ui.contains(b));

    let (mut t, b) = stage();
    t.ui.tween(b, Tween::new(faded(), ms(50)).then(|ui| say(ui, "too late")));
    t.ui.remove(b);
    t.ui.paint();
    assert!(!t.ui.needs_redraw());
    t.advance(ms(100));
    assert!(said(&mut t).is_empty());
}

#[test]
fn a_look_needs_no_layout_and_leaves_the_rectangle_alone() {
    let (mut t, b) = stage();
    let before = t.ui.rect(b);
    t.ui.set_look(b, Look { offset: vec2(50.0, 0.0), scale: 2.0, ..Look::default() });
    t.ui.paint();
    assert_eq!(t.ui.rect(b), before);
}

#[test]
fn clicks_follow_what_is_seen() {
    let (mut t, b) = stage();
    t.ui.set_look(b, Look { offset: vec2(200.0, 0.0), ..Look::default() });
    t.click_at(vec2(50.0, 50.0));
    assert!(said(&mut t).is_empty(), "nothing is there any more");
    t.click_at(vec2(250.0, 50.0));
    assert_eq!(said(&mut t), ["pressed"]);

    // Twice the size around the middle, so it reaches 150.
    t.ui.set_look(b, Look { scale: 2.0, ..Look::default() });
    t.click_at(vec2(140.0, 140.0));
    assert_eq!(said(&mut t), ["pressed"]);
    t.ui.set_look(b, Look { scale: 0.5, ..Look::default() });
    t.click_at(vec2(10.0, 10.0));
    assert!(said(&mut t).is_empty());
    t.ui.set_look(b, faded());
    t.click_at(vec2(50.0, 50.0));
    assert!(said(&mut t).is_empty(), "invisible");
}

#[test]
fn hover_is_noticed_when_a_node_moves_under_a_still_pointer() {
    let (mut t, b) = stage();
    t.move_to(vec2(250.0, 50.0));
    assert!(!t.ui.is_pointer_over(b));
    t.ui.on_pointer_over(b, |ui, over| say(ui, if over { "over" } else { "left" }));
    t.ui.tween(b, Tween::new(Look { offset: vec2(200.0, 0.0), ..Look::default() }, ms(100)));
    t.advance(ms(200));
    assert_eq!(said(&mut t), ["over"]);
}

/// Remembers where it was pressed, in its own coordinates.
#[derive(Default)]
struct Pad(Rc<RefCell<Vec<Vec2>>>);

impl Widget for Pad {
    fn event(&mut self, _: &mut Cx, e: &Event) -> bool {
        match e {
            Event::Press { pos, .. } | Event::Move { pos } | Event::Release { pos, .. } => {
                self.0.borrow_mut().push(*pos);
                true
            }
            _ => false,
        }
    }
}

#[test]
fn widgets_get_positions_that_match_their_own_rectangle() {
    let mut t = Harness::new(400.0, 400.0);
    let root = t.ui.root();
    let area = t.ui.add(root, Control);
    let outer = t.ui.add(area, MarginContainer::new(0.0).min_size((200.0, 200.0)));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let pad = t.ui.add(outer, Pad(seen.clone()));
    t.ui.set_look(outer, Look { offset: vec2(100.0, 100.0), ..Look::default() });
    t.ui.set_look(pad, Look { scale: 0.5, ..Look::default() });
    // The pad fills 0..200, is shown at 50..150, and then moved by 100.
    t.move_to(vec2(150.0, 200.0));
    t.press();
    t.move_to(vec2(250.0, 200.0));
    t.release();
    assert_eq!(*seen.borrow(), [(0.0, 100.0), (0.0, 100.0), (200.0, 100.0), (200.0, 100.0)].map(Vec2::from));
}

#[test]
fn a_popup_opens_where_its_owner_is_seen() {
    let (mut t, b) = stage();
    t.ui.set_look(b, Look { offset: vec2(200.0, 0.0), ..Look::default() });
    let menu = t.ui.attach_popup(b, PopupMenu::new(["One"]));
    assert_eq!(t.rect(menu).x, 200.0);
}

#[test]
fn the_frame_clock_runs_once_per_frame_until_told_to_stop() {
    let (mut t, _) = stage();
    let passed = Rc::new(RefCell::new(Vec::new()));
    let p = passed.clone();
    t.ui.on_frame(move |_, time| {
        p.borrow_mut().push(time);
        p.borrow().len() < 3
    });
    assert!(t.ui.needs_redraw());
    t.advance(ms(100));
    assert_eq!(*passed.borrow(), [ms(0), ms(10), ms(10)]);
    assert!(!t.ui.needs_redraw());
}

#[test]
fn a_frame_handler_may_start_another_one() {
    let (mut t, _) = stage();
    t.ui.on_frame(|ui, _| {
        ui.on_frame(|ui, _| {
            say(ui, "inner");
            false
        });
        false
    });
    t.advance(ms(50));
    assert_eq!(said(&mut t), ["inner"]);
    assert!(!t.ui.needs_redraw());
}
