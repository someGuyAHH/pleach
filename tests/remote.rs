//! Reaching the interface from other threads.

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use pleach::{prelude::*, testing::Harness};

const MOMENT: Duration = Duration::from_millis(10);

fn window() -> Harness {
    let mut t = Harness::new(200.0, 100.0);
    t.ui.insert_state(Vec::<usize>::new());
    t
}

fn seen(t: &Harness) -> &[usize] {
    t.ui.state::<Vec<usize>>()
}

#[test]
fn closures_from_another_thread_run_in_order() {
    let mut t = window();
    let remote = t.ui.remote();
    let work = move || (0..100).all(|i| remote.run(move |ui| ui.state_mut::<Vec<usize>>().push(i)));
    assert!(thread::spawn(work).join().unwrap());
    assert!(seen(&t).is_empty(), "nothing runs outside the event loop");
    t.advance(MOMENT);
    assert_eq!(seen(&t), (0..100).collect::<Vec<_>>());
}

#[test]
fn a_closure_never_runs_inside_the_call_that_queues_it() {
    let mut t = window();
    let remote = t.ui.remote();
    t.ui.remote().run(move |ui| {
        // Already on the interface's thread, and still only queued. A lock held here would hang.
        assert!(remote.run(|ui| ui.state_mut::<Vec<usize>>().push(2)));
        ui.state_mut::<Vec<usize>>().push(1);
    });
    t.advance(MOMENT);
    assert_eq!(seen(&t), [1]);
    t.advance(MOMENT);
    assert_eq!(seen(&t), [1, 2]);
}

#[test]
fn many_closures_wake_the_loop_once() {
    let mut t = window();
    let wakes = Arc::new(AtomicUsize::new(0));
    let remote = t.ui.remote();
    remote.run(|_| {});
    let count = wakes.clone();
    t.ui.on_wake(move || {
        count.fetch_add(1, Ordering::Relaxed);
    });
    assert_eq!(wakes.load(Ordering::Relaxed), 1, "something was already waiting");
    (0..50).for_each(|_| assert!(remote.run(|_| {})));
    assert_eq!(wakes.load(Ordering::Relaxed), 1);
    t.advance(MOMENT);
    (0..50).for_each(|_| assert!(remote.run(|_| {})));
    assert_eq!(wakes.load(Ordering::Relaxed), 2);
}

#[test]
fn only_closures_that_change_something_cause_a_redraw() {
    let mut t = window();
    let root = t.ui.root();
    let label = t.ui.add(root, Label::new("0"));
    t.ui.paint();
    let remote = t.ui.remote();
    remote.run(|_| {});
    t.advance(MOMENT);
    assert!(!t.ui.needs_redraw());
    remote.run(move |ui| ui[label].set_text("1"));
    t.advance(MOMENT);
    assert!(t.ui.needs_redraw());
}

/// Tells when it is dropped, and tries to queue something while that happens.
struct Dropped(Arc<AtomicUsize>, Remote);

impl Drop for Dropped {
    fn drop(&mut self) {
        assert!(!self.1.run(|_| {}));
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn closures_are_dropped_once_the_interface_is_gone() {
    let t = window();
    let remote = t.ui.remote();
    let drops = Arc::new(AtomicUsize::new(0));
    let guard = || Dropped(drops.clone(), remote.clone());
    let waiting = guard();
    assert!(remote.run(move |_| drop(waiting)));
    drop(t);
    assert_eq!(drops.load(Ordering::Relaxed), 1);
    let late = guard();
    assert!(!remote.run(move |_| drop(late)));
    assert_eq!(drops.load(Ordering::Relaxed), 2);
}
