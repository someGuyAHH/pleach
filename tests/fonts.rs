//! Text that needs a font from the system, found without holding up the window.
//!
//! What is installed differs between computers, so these compare against an interface that waits.

use std::{
    sync::mpsc::{Receiver, channel},
    time::Duration,
};

use pleach::{prelude::*, testing::Harness};

/// A label in an interface with an event loop, and what tells that loop to wake up.
fn live(text: &str) -> (Harness, Handle<Label>, Receiver<()>) {
    let mut t = Harness::new(400.0, 100.0);
    let (tx, rx) = channel();
    t.ui.on_wake(move || {
        tx.send(()).ok();
    });
    let root = t.ui.root();
    let label = t.ui.add(root, Label::new(text).h(Align::Start));
    (t, label, rx)
}

/// How wide the text is once its fonts are there.
fn settled_width(text: &str) -> f32 {
    let mut t = Harness::new(400.0, 100.0);
    let root = t.ui.root();
    let label = t.ui.add(root, Label::new(text).h(Align::Start));
    t.rect(label).w
}

fn wait(t: &mut Harness, rx: &Receiver<()>) {
    rx.recv_timeout(Duration::from_secs(60)).expect("no answer about fonts");
    t.advance(Duration::from_millis(10));
}

#[test]
fn text_is_measured_again_when_its_font_arrives() {
    for text in ["日本語の曲", "Mixed 한국어"] {
        let (mut t, label, rx) = live(text);
        t.ui.paint();
        assert!(!t.ui.needs_redraw());
        wait(&mut t, &rx);
        assert!(t.ui.needs_redraw());
        assert_eq!(t.rect(label).w, settled_width(text), "{text}");
    }
}

#[test]
fn plain_text_asks_for_nothing() {
    let (mut t, _, rx) = live("Plain text, ğüşiöç");
    t.ui.paint();
    assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
}

#[test]
fn letters_nobody_has_are_asked_for_once() {
    let (mut t, label, rx) = live("\u{F1234}");
    t.ui.paint();
    wait(&mut t, &rx);
    t.ui.paint();
    t.ui[label].set_text("again \u{F1234}");
    t.ui.paint();
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
}

#[test]
fn many_texts_at_once_get_few_answers() {
    let (mut t, _, rx) = live("");
    let root = t.ui.root();
    let list = t.ui.add(root, ItemList::new((0..40u32).map(|i| char::from_u32(0x4e00 + i).unwrap().to_string())));
    t.ui.props_mut(list).min_size = vec2(100.0, 1500.0);
    t.ui.paint();
    wait(&mut t, &rx);
    t.ui.paint();
    std::thread::sleep(Duration::from_millis(300));
    t.advance(Duration::from_millis(10));
    t.ui.paint();
    assert!(rx.try_iter().count() <= 2);
}

#[test]
fn a_font_family_named_by_the_theme_is_there_from_the_first_frame() {
    let width = |live: bool| {
        let mut t = Harness::new(400.0, 100.0);
        if live {
            t.ui.on_wake(|| {});
        }
        t.ui.set_theme(Theme::default().font("DejaVu Serif", 16.0));
        let root = t.ui.root();
        let label = t.ui.add(root, Label::new("Some text").h(Align::Start));
        t.rect(label).w
    };
    assert_eq!(width(true), width(false));
}

#[test]
fn loading_early_changes_nothing_else() {
    let (mut t, label, rx) = live("한국어");
    t.ui.load_system_fonts();
    t.ui.paint();
    wait(&mut t, &rx);
    assert_eq!(t.rect(label).w, settled_width("한국어"));
}

#[test]
fn waiting_for_the_theme_font_does_not_make_later_text_wait() {
    let (mut t, label, rx) = live("Some text");
    t.ui.set_theme(Theme::default().font("DejaVu Serif", 16.0));
    t.ui.paint();
    t.ui[label].set_text("日本語");
    t.ui.paint();
    wait(&mut t, &rx);
    assert!(t.ui.needs_redraw());
}
