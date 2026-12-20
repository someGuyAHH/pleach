//! Things that move: cards that grow, a notice that comes and goes, suggestions and shortcuts.

use std::time::Duration;

use pleach::prelude::*;

const QUICK: Duration = Duration::from_millis(160);
const SLOW: Duration = Duration::from_millis(300);
const FRUIT: [&str; 8] = ["Apple", "Apricot", "Banana", "Blackberry", "Cherry", "Fig", "Mango", "Melon"];

/// Counts the notices, so that an old one does not hide a newer one.
struct Notices(usize);

pub fn build(ui: &mut Ui) {
    ui.insert_state(Notices(0));
    let root = ui.root();
    let area = ui.add(root, Control);
    let page = ui.add(
        area,
        scene! {
            MarginContainer {
                margin: 24.0, anchor: Anchor::FullRect,
                VBoxContainer {
                    gap: 20.0,
                    HBoxContainer {
                        LineEdit { name: "Search", placeholder: "Search for fruit (Ctrl+F)", h_expand: true }
                        Switch { name: "Motion", text: "Motion" }
                    }
                    HBoxContainer { name: "Cards", gap: 20.0, v_expand: true }
                    HBoxContainer {
                        Button { name: "Notice", text: "Show a notice (Space)", variation: "primary" }
                        ProgressBar { name: "Bar", h_expand: true, v: Align::Center }
                    }
                }
            }
        },
    );
    let notice = ui.add(
        area,
        scene! {
            PanelContainer {
                anchor: Anchor::TopRight, anchor_margin: 16.0, visible: false,
                Label { name: "Text" }
            }
        },
    );
    ui.set_look(notice, hidden());

    let cards: Handle<HBoxContainer> = ui.get(page, "Cards");
    for text in ["Grow", "Move", "Fade"] {
        let card = ui.add(cards, PanelContainer::new().h_expand(true));
        ui.add(card, Label::new(text).h(Align::Center).v(Align::Center));
        let look = match text {
            "Grow" => Look { scale: 1.08, ..Look::default() },
            "Move" => Look { offset: vec2(0.0, -10.0), ..Look::default() },
            _ => Look { opacity: 0.4, ..Look::default() },
        };
        ui.on_pointer_over(card, move |ui, over| {
            ui.tween(card, Tween::new(if over { look } else { Look::default() }, QUICK));
        });
    }

    let search: Handle<LineEdit> = ui.get(page, "Search");
    ui.connect(search, LineEdit::TEXT_CHANGED, move |ui, text| {
        let text = text.to_lowercase();
        let found: Vec<_> = FRUIT.into_iter().filter(|f| f.to_lowercase().starts_with(&text)).collect();
        if text.is_empty() || found.is_empty() {
            return ui.close_popups();
        }
        let menu = ui.attach_popup(search, PopupMenu::new(found.clone()));
        ui.connect(menu, PopupMenu::ITEM_SELECTED, move |ui, i| {
            ui[search].set_text(found[i]);
            say(ui, notice, format!("{} it is", found[i]));
        });
    });
    ui.shortcut(Mods::CTRL + Key::Char('f'), move |ui| ui.focus(search));

    let motion: Handle<Switch> = ui.get(page, "Motion");
    let on = ui.motion();
    ui[motion].set_on(on);
    ui.connect(motion, Switch::TOGGLED, |ui, on| ui.set_motion(on));

    let (button, bar): (Handle<Button>, Handle<ProgressBar>) = (ui.get(page, "Notice"), ui.get(page, "Bar"));
    let start = move |ui: &mut Ui| {
        say(ui, notice, "This goes away by itself".into());
        // Fills the bar by hand, frame by frame.
        let mut time = 0.0;
        ui.on_frame(move |ui, passed| {
            time += passed.as_secs_f32();
            ui[bar].set_value(100.0 * (time / 1.5).min(1.0));
            time < 1.5
        });
    };
    ui.connect(button, Button::PRESSED, move |ui, _| start(ui));
    ui.shortcut(Key::Space, start);
    ui.shortcut(Key::PlayPause, move |ui| say(ui, notice, "The play key".into()));
}

fn hidden() -> Look {
    Look { opacity: 0.0, offset: vec2(40.0, 0.0), ..Look::default() }
}

/// Slides a notice in, and out again after a while.
fn say(ui: &mut Ui, notice: NodeId, text: String) {
    let label: Handle<Label> = ui.get(notice, "Text");
    ui[label].set_text(text);
    let notices = ui.state_mut::<Notices>();
    notices.0 += 1;
    let this = notices.0;
    ui.show(notice);
    ui.tween(notice, Tween::new(Look::default(), SLOW));
    ui.after(Duration::from_secs(2), move |ui| {
        if ui.state::<Notices>().0 == this {
            ui.tween(notice, Tween::new(hidden(), SLOW).ease(Ease::In).then(move |ui| ui.hide(notice)));
        }
    });
}

#[allow(dead_code)]
fn main() -> pleach::Result {
    App::new("Animation").size(720, 420).run(build)
}
