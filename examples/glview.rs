//! An OpenGL scene of your own inside the interface, driven from another thread like a video would be.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use pleach::prelude::*;

#[path = "shared/waves.rs"]
mod waves;

use waves::{Clock, Waves};

const FRAME: Duration = Duration::from_micros(16_667);

pub fn build(ui: &mut Ui) {
    let root = ui.root();
    let clock = Clock::default();
    let playing = Arc::new(AtomicBool::new(true));

    let area = ui.add(root, Control);
    let view = ui.add(area, GlView::new(Waves::new(clock.clone())).anchor(Anchor::FullRect, 0.0));
    let controls = ui.add(
        area,
        scene! {
            PanelContainer {
                anchor: Anchor::BottomWide, anchor_margin: 16.0,
                HBoxContainer {
                    Button { name: "Play", text: "Pause", variation: "primary" }
                    Label { name: "Status", text: "Press Fullscreen, then leave the mouse alone", h_expand: true, v: Align::Center }
                    Button { name: "Fullscreen", text: "Fullscreen" }
                }
            }
        },
    );
    let (play, full): (Handle<Button>, Handle<Button>) = (ui.get(controls, "Play"), ui.get(controls, "Fullscreen"));
    let status: Handle<Label> = ui.get(controls, "Status");

    // Sends a new frame 60 times a second until the window closes, and sleeps while paused.
    let (remote, on) = (ui.remote(), playing.clone());
    let player = thread::spawn(move || {
        let mut last = Instant::now();
        loop {
            while !on.load(Ordering::Relaxed) {
                thread::park();
                last = Instant::now();
            }
            thread::sleep(FRAME.saturating_sub(last.elapsed()));
            clock.advance(last.elapsed().as_secs_f32());
            last = Instant::now();
            if !remote.run(move |ui| ui.redraw_view(view)) {
                break;
            }
        }
    });

    ui.connect(play, Button::PRESSED, move |ui, _| {
        let now = !playing.load(Ordering::Relaxed);
        playing.store(now, Ordering::Relaxed);
        player.thread().unpark();
        ui[play].set_text(if now { "Pause" } else { "Play" });
    });
    ui.connect(full, Button::PRESSED, move |ui, _| {
        let on = !ui.is_fullscreen();
        ui.set_fullscreen(on);
        ui[full].set_text(if on { "Leave fullscreen" } else { "Fullscreen" });
        ui.after(Duration::from_secs(2), |ui| {
            if ui.is_fullscreen() {
                ui.hide_pointer();
            }
        });
    });
    ui.connect(view, GlView::FAILED, move |ui, message| ui[status].set_text(message));
}

#[allow(dead_code)]
fn main() -> pleach::Result {
    App::new("OpenGL view").size(800, 480).run(build)
}
