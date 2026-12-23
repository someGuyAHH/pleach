//! Nodes the user works with.

use std::time::Duration;

use pleach::prelude::*;

use super::{on, random};

#[derive(Default)]
struct Shop {
    coins: u32,
    helpers: u32,
}

const HELPER_PRICE: u32 = 10;

pub fn button(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                Label { name: "Coins", variation: "heading" }
                HBoxContainer {
                    Button { name: "Earn", text: "Earn a coin", variation: "primary" }
                    Button { name: "Hire", text: format!("Hire a helper for {HELPER_PRICE}") }
                    Button { name: "Reset", text: "Start over", variation: "flat" }
                }
            }
        },
    );
    ui.insert_state(Shop::default());
    let (earn, hire, reset) = (ui.get(s, "Earn"), ui.get(s, "Hire"), ui.get(s, "Reset"));
    let show = move |ui: &mut Ui| {
        let Shop { coins, helpers } = *ui.state();
        let coins_label: Handle<Label> = ui.get(s, "Coins");
        ui[coins_label].set_text(match helpers {
            0 => format!("Coins: {coins}"),
            n => format!("Coins: {coins}, and {n} more every second"),
        });
        ui.set_disabled(hire, coins < HELPER_PRICE);
    };
    show(ui);
    on(ui, earn, Button::PRESSED, move |ui, _| {
        ui.state_mut::<Shop>().coins += 1;
        show(ui);
    });
    on(ui, hire, Button::PRESSED, move |ui, _| {
        let shop = ui.state_mut::<Shop>();
        shop.coins -= HELPER_PRICE;
        shop.helpers += 1;
        if shop.helpers == 1 {
            ui.every(Duration::from_secs(1), move |ui| {
                let shop = ui.state_mut::<Shop>();
                shop.coins += shop.helpers;
                let working = shop.helpers > 0;
                show(ui);
                working
            });
        }
        show(ui);
    });
    on(ui, reset, Button::PRESSED, move |ui, _| {
        *ui.state_mut() = Shop::default();
        show(ui);
    });
}

const LUGGAGE: [&str; 5] = ["Passport", "Tickets", "Charger", "Socks", "Snacks"];

pub fn check_box(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                CheckBox { name: "All", text: "Everything" }
                HSeparator {}
                ..LUGGAGE.iter().map(|l| scene! { CheckBox { name: *l, text: *l } }),
                ProgressBar { name: "Bar", max: LUGGAGE.len() as f32 }
                Label { name: "Summary", text: "Nothing packed yet" }
            }
        },
    );
    let all: Handle<CheckBox> = ui.get(s, "All");
    let boxes = LUGGAGE.map(|l| ui.get::<CheckBox>(s, l));
    let (bar, summary): (Handle<ProgressBar>, Handle<Label>) = (ui.get(s, "Bar"), ui.get(s, "Summary"));
    let show = move |ui: &mut Ui| {
        let packed = boxes.iter().filter(|b| ui[**b].get_on()).count();
        ui[all].set_on(packed == boxes.len());
        ui[bar].set_value(packed as f32);
        ui[summary].set_text(match packed {
            0 => "Nothing packed yet".into(),
            n if n == boxes.len() => "Ready to go".into(),
            n => format!("{n} of {} packed", boxes.len()),
        });
    };
    on(ui, all, CheckBox::TOGGLED, move |ui, yes| {
        boxes.iter().for_each(|b| ui[*b].set_on(yes));
        show(ui);
    });
    for b in boxes {
        on(ui, b, CheckBox::TOGGLED, move |ui, _| show(ui));
    }
}

const LAMPS: [(&str, u32); 3] = [("Kitchen", 60), ("Hall", 40), ("Garden", 100)];

pub fn switch(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                Switch { name: "Main", text: "Main switch", on: true }
                HSeparator {}
                VBoxContainer {
                    name: "Rooms",
                    ..LAMPS.iter().map(|(room, _)| scene! {
                        HBoxContainer {
                            ColorRect { name: format!("{room} lamp"), min_size: (48, 24), v: Align::Center }
                            Switch { name: *room, text: *room }
                        }
                    }),
                }
                Label { name: "Power" }
            }
        },
    );
    let (main, power): (Handle<Switch>, Handle<Label>) = (ui.get(s, "Main"), ui.get(s, "Power"));
    let show = move |ui: &mut Ui| {
        let live = ui[main].get_on();
        let mut watts = 0;
        for (room, w) in LAMPS {
            let (switch, lamp): (Handle<Switch>, Handle<ColorRect>) =
                (ui.get(s, room), ui.get(s, &format!("{room} lamp")));
            let lit = live && ui[switch].get_on();
            ui[lamp].set_color(Color::hex(if lit { 0xffd34d } else { 0x8a8a8a }));
            watts += if lit { w } else { 0 };
        }
        let rooms = ui.find(s, "Rooms").expect("it was just built");
        ui.set_disabled(rooms, !live);
        ui[power].set_text(format!("Using {watts} W"));
    };
    show(ui);
    on(ui, main, Switch::TOGGLED, move |ui, _| show(ui));
    for (room, _) in LAMPS {
        let switch = ui.get(s, room);
        on(ui, switch, Switch::TOGGLED, move |ui, _| show(ui));
    }
}

/// Names and lengths in metres.
const UNITS: [(&str, f64); 7] = [
    ("millimetres", 0.001),
    ("centimetres", 0.01),
    ("metres", 1.0),
    ("kilometres", 1000.0),
    ("inches", 0.0254),
    ("feet", 0.3048),
    ("miles", 1609.344),
];

pub fn option_button(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                HBoxContainer {
                    SpinBox { name: "Amount", max: 100_000.0, step: 0.5, value: 26.0, h_expand: true }
                    OptionButton { name: "From", items: UNITS.map(|u| u.0), selected: 6 }
                    Label { text: "in" }
                    OptionButton { name: "To", items: UNITS.map(|u| u.0), selected: 3 }
                    Button { name: "Swap", text: "Swap" }
                }
                Label { name: "Result", variation: "heading" }
            }
        },
    );
    let (amount, swap) = (ui.get(s, "Amount"), ui.get(s, "Swap"));
    let (from, to): (Handle<OptionButton>, Handle<OptionButton>) = (ui.get(s, "From"), ui.get(s, "To"));
    let show = move |ui: &mut Ui| {
        let (a, b) = (ui[from].get_selected().unwrap_or(0), ui[to].get_selected().unwrap_or(0));
        let n: f32 = SpinBox::get_value(&ui[amount]);
        let result: Handle<Label> = ui.get(s, "Result");
        let converted = number(n as f64 * UNITS[a].1 / UNITS[b].1);
        ui[result].set_text(format!("{} {} = {converted} {}", number(n as f64), UNITS[a].0, UNITS[b].0));
    };
    show(ui);
    on(ui, amount, SpinBox::VALUE_CHANGED, move |ui, _| show(ui));
    for menu in [from, to] {
        on(ui, menu, OptionButton::ITEM_SELECTED, move |ui, _| show(ui));
    }
    on(ui, swap, Button::PRESSED, move |ui, _| {
        let (a, b) = (*ui[from].get_selected(), *ui[to].get_selected());
        ui[from].set_selected(b);
        ui[to].set_selected(a);
        show(ui);
    });
}

/// Up to four decimals, without trailing zeros.
fn number(v: f64) -> String {
    let text = format!("{v:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

struct Guessing {
    secret: usize,
    tries: usize,
}

impl Guessing {
    fn new() -> Self {
        Guessing { secret: random(100) + 1, tries: 0 }
    }
}

pub fn line_edit(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                LineEdit { name: "Guess", placeholder: "Your guess" }
                Label { name: "Typing", text: "Waiting for a number", variation: "muted" }
                Label { name: "Answer", variation: "heading" }
            }
        },
    );
    ui.insert_state(Guessing::new());
    let guess: Handle<LineEdit> = ui.get(s, "Guess");
    let (typing, answer): (Handle<Label>, Handle<Label>) = (ui.get(s, "Typing"), ui.get(s, "Answer"));
    on(ui, guess, LineEdit::TEXT_CHANGED, move |ui, text| {
        ui[typing].set_text(match text.trim().parse::<usize>() {
            Ok(n @ 1..=100) => format!("Press Enter to guess {n}"),
            Ok(_) => "It has to be from 1 to 100".into(),
            Err(_) if text.is_empty() => "Waiting for a number".into(),
            Err(_) => format!("“{text}” is not a number"),
        });
    });
    on(ui, guess, LineEdit::SUBMITTED, move |ui, text| {
        let Ok(n @ 1..=100) = text.trim().parse::<usize>() else { return };
        let game = ui.state_mut::<Guessing>();
        game.tries += 1;
        let verdict = match n.cmp(&game.secret) {
            std::cmp::Ordering::Less => format!("Higher than {n}"),
            std::cmp::Ordering::Greater => format!("Lower than {n}"),
            std::cmp::Ordering::Equal => {
                let tries = std::mem::replace(game, Guessing::new()).tries;
                format!("{n} it is! Tries: {tries}. I picked a new one.")
            }
        };
        ui[answer].set_text(verdict);
        ui[guess].set_text("");
        ui[typing].set_text("Waiting for a number");
    });
}

/// A button and how it rewrites the text.
type Rewrite = (&'static str, fn(&str) -> String);

pub fn text_edit(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                v_expand: true,
                TextEdit { name: "Text", text: "pears\napples\nplums\ncherries", v_expand: true, min_size: (0, 140) }
                HBoxContainer {
                    Label { name: "Counts", h_expand: true }
                    Button { name: "Sort", text: "Sort lines" }
                    Button { name: "Upper", text: "Upper case" }
                    Button { name: "Clear", text: "Clear", variation: "flat" }
                }
            }
        },
    );
    let (text, counts): (Handle<TextEdit>, Handle<Label>) = (ui.get(s, "Text"), ui.get(s, "Counts"));
    let show = move |ui: &mut Ui| {
        let t = ui[text].get_text();
        let (lines, words, letters) = (t.lines().count(), t.split_whitespace().count(), t.chars().count());
        ui[counts].set_text(format!("Lines: {lines}   Words: {words}   Characters: {letters}"));
    };
    show(ui);
    on(ui, text, TextEdit::TEXT_CHANGED, move |ui, _| show(ui));
    let edits: [Rewrite; 3] = [
        ("Sort", |t| {
            let mut lines: Vec<_> = t.lines().collect();
            lines.sort_unstable();
            lines.join("\n")
        }),
        ("Upper", |t| t.to_uppercase()),
        ("Clear", |_| String::new()),
    ];
    for (name, edit) in edits {
        let button = ui.get(s, name);
        on(ui, button, Button::PRESSED, move |ui, _| {
            let new = edit(ui[text].get_text());
            ui[text].set_text(new);
            show(ui);
        });
    }
}

pub fn spin_box(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                HBoxContainer {
                    SpinBox { name: "Count", min: 1.0, max: 12.0, value: 3.0 }
                    Label { text: "dice with" }
                    SpinBox { name: "Sides", min: 2.0, max: 100.0, value: 6.0 }
                    Label { text: "sides" }
                    Button { name: "Roll", text: "Roll", variation: "primary" }
                }
                Label { name: "Range", variation: "muted" }
                Label { name: "Total", variation: "heading" }
                Label { name: "Dice", autowrap: true }
            }
        },
    );
    let (count, sides): (Handle<SpinBox>, Handle<SpinBox>) = (ui.get(s, "Count"), ui.get(s, "Sides"));
    let (range, total, dice): (Handle<Label>, Handle<Label>, Handle<Label>) =
        (ui.get(s, "Range"), ui.get(s, "Total"), ui.get(s, "Dice"));
    let show = move |ui: &mut Ui| {
        let (n, d) = (ui[count].get_value(), ui[sides].get_value());
        ui[range].set_text(format!("Anything from {n} to {}", n * d));
    };
    show(ui);
    for spin in [count, sides] {
        on(ui, spin, SpinBox::VALUE_CHANGED, move |ui, _| show(ui));
    }
    let roll = ui.get(s, "Roll");
    on(ui, roll, Button::PRESSED, move |ui, _| {
        let (n, d) = (ui[count].get_value() as usize, ui[sides].get_value() as usize);
        let rolled: Vec<_> = (0..n).map(|_| random(d) + 1).collect();
        ui[total].set_text(format!("Total: {}", rolled.iter().sum::<usize>()));
        ui[dice].set_text(rolled.iter().map(usize::to_string).collect::<Vec<_>>().join(" + "));
    });
}

pub fn h_slider(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                GridContainer {
                    columns: 3,
                    Label { text: "Celsius" }
                    HSlider { name: "C", min: -40.0, max: 120.0, h_expand: true }
                    Label { name: "C text", min_size: (64, 0), align: Align::End }
                    Label { text: "Fahrenheit" }
                    HSlider { name: "F", min: -40.0, max: 248.0, h_expand: true }
                    Label { name: "F text", min_size: (64, 0), align: Align::End }
                }
                Label { name: "Water", variation: "heading" }
                HSeparator {}
                HBoxContainer {
                    Switch { name: "Play", text: "Play" }
                    HSlider { name: "Position", max: 60.0, step: 0.0, secondary: Some((0.0, 25.0)), h_expand: true }
                    Label { name: "Time", text: "0:00", min_size: (44, 0), align: Align::End }
                }
            }
        },
    );
    let (c, f): (Handle<HSlider>, Handle<HSlider>) = (ui.get(s, "C"), ui.get(s, "F"));
    let show = move |ui: &mut Ui, celsius: f32| {
        let fahrenheit = celsius * 1.8 + 32.0;
        ui[c].set_value(celsius);
        ui[f].set_value(fahrenheit);
        let water = match celsius {
            c if c <= 0.0 => "Water freezes",
            c if c >= 100.0 => "Water boils",
            _ => "Water stays liquid",
        };
        for (name, text) in
            [("C text", format!("{celsius:.0} °C")), ("F text", format!("{fahrenheit:.0} °F")), ("Water", water.into())]
        {
            let label: Handle<Label> = ui.get(s, name);
            ui[label].set_text(text);
        }
    };
    show(ui, 21.0);
    on(ui, c, HSlider::VALUE_CHANGED, show);
    on(ui, f, HSlider::VALUE_CHANGED, move |ui, v| show(ui, (v - 32.0) / 1.8));
    play_pretend_song(ui, s);
}

/// A position that moves by itself. Nothing here has to ask whether the user is dragging it.
fn play_pretend_song(ui: &mut Ui, s: NodeId) {
    let (position, play): (Handle<HSlider>, Handle<Switch>) = (ui.get(s, "Position"), ui.get(s, "Play"));
    let time: Handle<Label> = ui.get(s, "Time");
    let show = move |ui: &mut Ui, v: f32| ui[time].set_text(format!("{}:{:02}", v as u32 / 60, v as u32 % 60));
    on(ui, position, HSlider::VALUE_CHANGED, show);
    for signal in [HSlider::DRAG_STARTED, HSlider::DRAG_ENDED] {
        on(ui, position, signal, |_, _| {});
    }
    on(ui, play, Switch::TOGGLED, move |ui, yes| {
        if !yes {
            return;
        }
        const STEP: f32 = 0.1;
        ui.every(Duration::from_secs_f32(STEP), move |ui| {
            if !ui.contains(position) || !ui[play].get_on() {
                return false;
            }
            let at = (ui[position].get_value() + STEP) % 60.0;
            ui[position].set_value(at);
            let loaded = ui[position].get_secondary().map_or(0.0, |s| s.1);
            ui[position].set_secondary(Some((0.0, (loaded + STEP * 2.0).min(60.0))));
            let at = ui[position].get_value();
            show(ui, at);
            true
        });
    });
}

const BANDS: [&str; 6] = ["60 Hz", "150 Hz", "400 Hz", "1 kHz", "2.4 kHz", "15 kHz"];
const PRESETS: [(&str, [f32; 6]); 4] = [
    ("Flat", [0.0; 6]),
    ("More bass", [8.0, 6.0, 2.0, 0.0, 0.0, 0.0]),
    ("Voice", [-8.0, -3.0, 2.0, 5.0, 4.0, -2.0]),
    ("Old radio", [-12.0, -9.0, 3.0, 6.0, -4.0, -12.0]),
];

/// The levels before the last move, to know how far a band went.
struct Equalizer([f32; 6]);

pub fn v_slider(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                v_expand: true,
                HBoxContainer {
                    OptionButton { name: "Preset", items: PRESETS.map(|p| p.0), selected: 0 }
                    CheckBox { name: "Together", text: "Move the bands together" }
                }
                HBoxContainer {
                    v_expand: true,
                    ..BANDS.iter().map(|b| scene! {
                        VBoxContainer {
                            h_expand: true,
                            Label { name: format!("{b} level"), align: Align::Center }
                            VSlider { name: *b, min: -12.0, max: 12.0, v_expand: true, min_size: (0, 150), h: Align::Center }
                            Label { text: *b, align: Align::Center, variation: "muted" }
                        }
                    }),
                }
            }
        },
    );
    ui.insert_state(Equalizer([0.0; 6]));
    let bands = BANDS.map(|b| ui.get::<VSlider>(s, b));
    let (preset, together): (Handle<OptionButton>, Handle<CheckBox>) = (ui.get(s, "Preset"), ui.get(s, "Together"));
    let show = move |ui: &mut Ui, levels: [f32; 6]| {
        for (i, v) in levels.into_iter().enumerate() {
            ui[bands[i]].set_value(v);
            let level: Handle<Label> = ui.get(s, &format!("{} level", BANDS[i]));
            ui[level].set_text(if v == 0.0 { "0 dB".into() } else { format!("{v:+.0} dB") });
        }
        ui.state_mut::<Equalizer>().0 = levels;
        ui[preset].set_selected(PRESETS.iter().position(|p| p.1 == levels));
    };
    show(ui, [0.0; 6]);
    on(ui, preset, OptionButton::ITEM_SELECTED, move |ui, i| show(ui, PRESETS[i].1));
    on(ui, together, CheckBox::TOGGLED, |_, _| {});
    for (i, band) in bands.into_iter().enumerate() {
        on(ui, band, VSlider::VALUE_CHANGED, move |ui, v| {
            let mut levels = ui.state::<Equalizer>().0;
            let moved = v - levels[i];
            if ui[together].get_on() {
                levels = levels.map(|l| (l + moved).clamp(-12.0, 12.0));
            }
            levels[i] = v;
            show(ui, levels);
        });
    }
}

struct Todo(Vec<(String, bool)>);

/// A button and what it does to the selected row.
type RowAction = (&'static str, Box<dyn Fn(&mut Ui, usize)>);

pub fn item_list(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                v_expand: true,
                LineEdit { name: "New", placeholder: "Something to do, then Enter" }
                ItemList { name: "Tasks", v_expand: true, min_size: (0, 150) }
                HBoxContainer {
                    Label { name: "Left", h_expand: true }
                    Button { name: "Up", text: "Move up" }
                    Button { name: "Done", text: "Done" }
                    Button { name: "Remove", text: "Remove", variation: "flat" }
                }
            }
        },
    );
    ui.insert_state(Todo(
        [("Water the plants", true), ("Call the bank", false), ("Fix the fence", false)]
            .map(|(t, d)| (t.into(), d))
            .into(),
    ));
    let (new, tasks): (Handle<LineEdit>, Handle<ItemList>) = (ui.get(s, "New"), ui.get(s, "Tasks"));
    let show = move |ui: &mut Ui, select: Option<usize>| {
        ui.with_state(|ui, Todo(list): &mut Todo| {
            ui[tasks].set_items(list.iter().map(|(t, done)| if *done { format!("{t} (done)") } else { t.clone() }));
            ui[tasks].set_selected(select.filter(|_| !list.is_empty()).map(|i| i.min(list.len() - 1)));
            let left: Handle<Label> = ui.get(s, "Left");
            ui[left].set_text(match list.iter().filter(|t| !t.1).count() {
                0 => "All done".into(),
                n => format!("{n} left"),
            });
        });
        let at = ui[tasks].get_selected();
        for (name, off) in [("Up", at.unwrap_or(0) == 0), ("Done", at.is_none()), ("Remove", at.is_none())] {
            let button = ui.find(s, name).expect("it was just built");
            ui.set_disabled(button, off);
        }
    };
    show(ui, Some(1));

    on(ui, new, LineEdit::SUBMITTED, move |ui, text| {
        if !text.trim().is_empty() {
            let list = &mut ui.state_mut::<Todo>().0;
            list.push((text.trim().into(), false));
            let last = list.len() - 1;
            ui[new].set_text("");
            show(ui, Some(last));
        }
    });
    on(ui, tasks, ItemList::ITEM_SELECTED, move |ui, i| show(ui, Some(i)));
    let toggle = move |ui: &mut Ui, i: usize| {
        let done = &mut ui.state_mut::<Todo>().0[i].1;
        *done = !*done;
        show(ui, Some(i));
    };
    on(ui, tasks, ItemList::ITEM_ACTIVATED, toggle);
    let buttons: [RowAction; 3] = [
        ("Done", Box::new(toggle)),
        (
            "Up",
            Box::new(move |ui, i| {
                ui.state_mut::<Todo>().0.swap(i, i - 1);
                show(ui, Some(i - 1));
            }),
        ),
        (
            "Remove",
            Box::new(move |ui, i| {
                ui.state_mut::<Todo>().0.remove(i);
                show(ui, Some(i));
            }),
        ),
    ];
    for (name, act) in buttons {
        let button = ui.get(s, name);
        on(ui, button, Button::PRESSED, move |ui, _| {
            if let Some(i) = ui[tasks].get_selected() {
                act(ui, i);
            }
        });
    }
}

const SONGS: [&str; 3] = ["Morning ferry", "Salt and rope", "Last light"];

/// Songs are numbers here, and their names are made up from them.
struct Music {
    queue: Vec<u64>,
    /// How many times something was queued, so that the same song can be in there twice.
    added: u64,
    /// Names and how many songs are in them.
    playlists: Vec<(&'static str, usize)>,
}

const LIBRARY_SIZE: u64 = 10_000;
const ADD: Icon = Icon::path("M11 5h2v6h6v2h-6v6h-2v-6H5v-2h6z", 24.0);
const REMOVE: Icon = Icon::path("M5 11h14v2H5z", 24.0);

fn song(n: u64) -> (String, String) {
    let first = ["Paper", "Quiet", "Northern", "Second", "Glass", "Hollow", "Golden", "Slow", "Borrowed"];
    let second =
        ["Harbour", "Machines", "Lights", "Summer", "Letters", "River", "Station", "Fever", "Garden", "Stairs"];
    let artist = ["The Lamplighters", "Ada Moreno", "Low Tide", "Ivo & Son", "Marrow", "Kestrel Radio", "Nine Doors"];
    let pick = |from: &[&str], by: u64| from[(n / by) as usize % from.len()].to_string();
    (format!("{} {}", pick(&first, 1), pick(&second, 7)), pick(&artist, 3))
}

/// The row of a song, with one button. The colour stands in for its cover.
fn song_row(n: u64, icon: Icon) -> Scene {
    let (title, artist) = song(n);
    let hue = |k: u64| (60 + n * k % 160) as u8;
    scene! {
        MarginContainer {
            margin: 5.0,
            HBoxContainer {
                ColorRect { color: Color::rgb(hue(37), hue(61), hue(97)), min_size: (34, 34), v: Align::Center }
                VBoxContainer {
                    gap: 0.0, h_expand: true, v: Align::Center,
                    Label { name: "Title", text: title, ellipsis: true }
                    Label { text: artist, ellipsis: true, variation: "muted" }
                }
                Button { name: "Do", icon: icon, variation: "flat", v: Align::Center }
            }
        }
    }
}

pub fn virtual_list(ui: &mut Ui, page: NodeId) {
    ui.insert_state(Music {
        queue: (1..=4).map(|n| n * 1311 % LIBRARY_SIZE).collect(),
        added: 4,
        playlists: vec![("Morning", 12), ("Long drives", 48), ("For the rain", 7)],
    });
    let s = ui.add(
        page,
        scene! {
            HBoxContainer {
                v_expand: true, min_size: (0, 300),
                VBoxContainer {
                    h_expand: true,
                    Label { text: "Library", variation: "heading" }
                    PanelContainer { name: "Library", v_expand: true, padding: 2.0 }
                }
                VBoxContainer {
                    h_expand: true,
                    Label { text: "Queue", variation: "heading" }
                    PanelContainer { name: "Queue", v_expand: true, padding: 2.0 }
                }
                VBoxContainer {
                    h_expand: true,
                    Label { text: "Playlists", variation: "heading" }
                    PanelContainer { name: "Playlists", v_expand: true, padding: 2.0 }
                    PanelContainer {
                        name: "Playing",
                        VBoxContainer {
                            gap: 0.0,
                            Label { text: "Now playing", variation: "muted" }
                            Label { text: song(0).0, ellipsis: true }
                        }
                    }
                }
            }
        },
    );
    let [left, right, side, playing] =
        ["Library", "Queue", "Playlists", "Playing"].map(|n| ui.find(s, n).expect("it was just built"));
    // An entry of the queue is the song and, above that, a number of its own.
    let queued = |ui: &Ui, i: usize| ui.state::<Music>().queue[i];
    let queue = VirtualList::new(48.0, move |ui, i| song_row(queued(ui, i) % LIBRARY_SIZE, REMOVE)).key(queued);
    let queue = ui.add(right, queue.count(4).reorderable(true).accepts_rows(true));
    let insert = move |ui: &mut Ui, songs: Vec<usize>, at: usize| {
        let music = ui.state_mut::<Music>();
        for (n, song) in songs.into_iter().enumerate() {
            music.added += 1;
            music.queue.insert(at + n, music.added * LIBRARY_SIZE + song as u64);
        }
        let count = music.queue.len();
        ui[queue].set_count(count);
    };
    let take_out = move |ui: &mut Ui, which: Vec<u64>| {
        let music = ui.state_mut::<Music>();
        music.queue.retain(|q| !which.contains(q));
        let count = music.queue.len();
        ui[queue].set_count(count);
    };
    let append = move |ui: &mut Ui, song: usize| {
        let end = ui[queue].get_count();
        insert(ui, vec![song], end);
        ui[queue].scroll_to_row(end);
    };

    let library = VirtualList::new(48.0, |_, i| song_row(i as u64, ADD)).on_built(move |ui, row, i| {
        let add = ui.get(row, "Do");
        on(ui, add, Button::PRESSED, move |ui, _| append(ui, i));
    });
    let library = ui.add(
        left,
        library.count(LIBRARY_SIZE as usize).draggable(true).drag_label(|_, rows| match rows {
            [one] => song(*one as u64).0,
            more => format!("{} songs", more.len()),
        }),
    );
    on(ui, library, VirtualList::SELECTION_CHANGED, |_, _| {});
    on(ui, library, VirtualList::ROW_ACTIVATED, append);

    // Songs go onto a playlist, from the library or from the panel below the list.
    let playlists = VirtualList::new(36.0, |ui, i| {
        let (name, songs) = ui.state::<Music>().playlists[i];
        scene! {
            MarginContainer {
                margin: 8.0,
                HBoxContainer {
                    Label { text: name, ellipsis: true, h_expand: true }
                    Label { name: "Songs", text: songs.to_string(), variation: "muted" }
                }
            }
        }
    });
    let playlists = ui.add(side, playlists.count(3).accepts_onto(|_, _| true));
    ui.set_draggable(playing, song(0).0, 0_u64);
    on(ui, playlists, VirtualList::DROPPED_ONTO, move |ui, d| {
        let songs = match &d.what {
            Dragged::Rows { rows, .. } => rows.len(),
            Dragged::Node { .. } => 1,
            Dragged::Files(files) => files.len(),
        };
        ui.state_mut::<Music>().playlists[d.row].1 += songs;
        ui[playlists].refresh_row(d.row);
    });

    ui[queue].set_on_built(move |ui, row, i| {
        let (entry, remove) = (queued(ui, i), ui.get(row, "Do"));
        on(ui, remove, Button::PRESSED, move |ui, _| take_out(ui, vec![entry]));
    });
    on(ui, queue, VirtualList::ROWS_DROPPED, move |ui, d| insert(ui, d.rows, d.to));
    on(ui, queue, VirtualList::ROWS_MOVED, move |ui, m| {
        m.apply(&mut ui.state_mut::<Music>().queue);
        ui[queue].refresh();
    });
    on(ui, queue, VirtualList::MENU_REQUESTED, move |ui, m| {
        let menu = ui.open_popup(queue, Rect::at(m.pos, Vec2::ZERO), PopupMenu::new(["Remove"]));
        on(ui, menu, PopupMenu::ITEM_SELECTED, move |ui, _| {
            let which = ui[queue].get_selected().into_iter().map(|i| queued(ui, i)).collect();
            take_out(ui, which);
        });
    });
}

pub fn popup_menu(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                VBoxContainer { name: "Songs" }
                Button { name: "Reset", text: "Bring them back", variation: "flat", h: Align::Start }
            }
        },
    );
    let songs = ui.find(s, "Songs").expect("it was just built");
    SONGS.iter().for_each(|t| add_song(ui, songs, t, usize::MAX));
    let reset = ui.get(s, "Reset");
    on(ui, reset, Button::PRESSED, move |ui, _| {
        ui.clear(songs);
        SONGS.iter().for_each(|t| add_song(ui, songs, t, usize::MAX));
    });
}

fn add_song(ui: &mut Ui, songs: NodeId, title: &str, at: usize) {
    let at = at.min(ui.children(songs).len());
    let row = ui.insert(
        songs,
        at,
        scene! {
            PanelContainer {
                HBoxContainer {
                    Label { name: "Title", text: title, h_expand: true }
                    Button { name: "More", text: "More" }
                }
            }
        },
    );
    let more: Handle<Button> = ui.get(row, "More");
    let title: String = title.into();
    on(ui, more, Button::PRESSED, move |ui, _| {
        let menu = ui.open_popup(more, ui.rect(more), PopupMenu::new(["Play next", "Duplicate", "Remove"]));
        let title = title.clone();
        on(ui, menu, PopupMenu::ITEM_SELECTED, move |ui, i| match i {
            0 => ui.move_to(row, 0),
            1 => {
                let at = ui.children(songs).iter().position(|c| *c == row).map_or(0, |i| i + 1);
                add_song(ui, songs, &title, at);
            }
            _ => ask_to_remove(ui, row, &title),
        });
    });
}

fn ask_to_remove(ui: &mut Ui, row: NodeId, title: &str) {
    let dialog = ui.open_dialog(scene! {
        PanelContainer {
            VBoxContainer {
                Label { text: format!("Remove “{title}”?"), variation: "heading" }
                Label { text: "You can bring it back with the button below the list." }
                HBoxContainer {
                    h: Align::End,
                    Button { name: "Keep", text: "Keep it" }
                    Button { name: "Remove", text: "Remove", variation: "primary" }
                }
            }
        }
    });
    let (keep, remove): (Handle<Button>, Handle<Button>) = (ui.get(dialog, "Keep"), ui.get(dialog, "Remove"));
    on(ui, keep, Button::PRESSED, move |ui, _| ui.close_dialog(dialog));
    on(ui, remove, Button::PRESSED, move |ui, _| {
        ui.close_dialog(dialog);
        ui.remove(row);
    });
}
