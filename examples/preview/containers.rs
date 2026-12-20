//! Nodes that arrange other nodes.

use pleach::prelude::*;

use super::{on, random};

const ANCHORS: [(&str, Anchor); 16] = [
    ("TopLeft", Anchor::TopLeft),
    ("CenterTop", Anchor::CenterTop),
    ("TopRight", Anchor::TopRight),
    ("CenterRight", Anchor::CenterRight),
    ("BottomRight", Anchor::BottomRight),
    ("CenterBottom", Anchor::CenterBottom),
    ("BottomLeft", Anchor::BottomLeft),
    ("CenterLeft", Anchor::CenterLeft),
    ("Center", Anchor::Center),
    ("TopWide", Anchor::TopWide),
    ("HCenterWide", Anchor::HCenterWide),
    ("BottomWide", Anchor::BottomWide),
    ("LeftWide", Anchor::LeftWide),
    ("VCenterWide", Anchor::VCenterWide),
    ("RightWide", Anchor::RightWide),
    ("FullRect", Anchor::FullRect),
];

pub fn control(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                v_expand: true,
                HBoxContainer {
                    Label { text: "Anchor" }
                    OptionButton { name: "Anchor", items: ANCHORS.map(|a| a.0) }
                    Label { text: "Margin" }
                    HSlider { name: "Margin", max: 60.0, value: 12.0, h_expand: true }
                }
                PanelContainer {
                    padding: 0.0, v_expand: true,
                    Control {
                        min_size: (0, 220),
                        Button { name: "Runner", anchor_margin: 12.0, variation: "primary" }
                    }
                }
            }
        },
    );
    let (anchor, runner): (Handle<OptionButton>, Handle<Button>) = (ui.get(s, "Anchor"), ui.get(s, "Runner"));
    let go = move |ui: &mut Ui, i: usize| {
        ui[anchor].set_selected(i);
        ui[runner].set_text(ANCHORS[i].0);
        ui.props_mut(runner).anchor = ANCHORS[i].1;
    };
    go(ui, 0);
    on(ui, anchor, OptionButton::ITEM_SELECTED, go);
    on(ui, runner, Button::PRESSED, move |ui, _| {
        let now = ui[anchor].get_selected().unwrap_or(0);
        go(ui, (now + 1) % ANCHORS.len());
    });
    let margin = ui.get(s, "Margin");
    on(ui, margin, HSlider::VALUE_CHANGED, move |ui, v| ui.props_mut(runner).anchor_margin = v);
}

pub fn boxes<const VERTICAL: bool>(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                v_expand: true,
                HBoxContainer {
                    Button { name: "Add", text: "Add" }
                    Button { name: "Remove", text: "Remove" }
                    OptionButton { name: "Align", items: ["Start", "Center", "End"], selected: 0 }
                    Label { text: "Gap" }
                    HSlider { name: "Gap", max: 40.0, value: 8.0, h_expand: true }
                }
                PanelContainer { name: "Frame", v_expand: true, min_size: (0, 120) }
            }
        },
    );
    let frame = ui.find(s, "Frame").expect("it was just built");
    let row = ui.add(frame, BoxContainer::<VERTICAL>::new().gap(8.0));
    let grow = move |ui: &mut Ui| {
        let n = ui.children(row).len() + 1;
        let child = ui.add(row, Button::new(format!("{n}")));
        on(ui, child, Button::PRESSED, move |ui, _| {
            let p = ui.props_mut(child);
            let expand = if VERTICAL { &mut p.v_expand } else { &mut p.h_expand };
            *expand = !*expand;
            p.variation = if *expand { "primary" } else { "" }.into();
        });
    };
    (0..3).for_each(|_| grow(ui));

    let (add, remove, align, gap) = (ui.get(s, "Add"), ui.get(s, "Remove"), ui.get(s, "Align"), ui.get(s, "Gap"));
    on(ui, add, Button::PRESSED, move |ui, _| grow(ui));
    on(ui, remove, Button::PRESSED, move |ui, _| {
        if let Some(last) = ui.children(row).last().copied() {
            ui.remove(last);
        }
    });
    on(ui, align, OptionButton::ITEM_SELECTED, move |ui, i| {
        ui[row].set_align([Align::Start, Align::Center, Align::End][i]);
    });
    on(ui, gap, HSlider::VALUE_CHANGED, move |ui, v| ui[row].set_gap(v));
}

#[derive(Default)]
struct LightsOut {
    moves: usize,
}

/// Lit cells are primary buttons.
const LIT: &str = "primary";

pub fn grid(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                HBoxContainer {
                    Label { text: "Columns" }
                    SpinBox { name: "Columns", min: 2.0, max: 8.0, value: 5.0 }
                    Button { name: "New", text: "New puzzle" }
                }
                GridContainer { name: "Grid", gap: 4.0, h: Align::Start }
                Label { name: "Status", variation: "heading" }
            }
        },
    );
    ui.insert_state(LightsOut::default());
    let (columns, new): (Handle<SpinBox>, Handle<Button>) = (ui.get(s, "Columns"), ui.get(s, "New"));
    let deal = move |ui: &mut Ui| deal_lights(ui, s, ui[columns].get_value() as usize);
    deal(ui);
    on(ui, new, Button::PRESSED, move |ui, _| deal(ui));
    on(ui, columns, SpinBox::VALUE_CHANGED, move |ui, _| deal(ui));
}

const LIGHT_ROWS: usize = 5;

fn deal_lights(ui: &mut Ui, s: NodeId, columns: usize) {
    let (grid, status): (Handle<GridContainer>, Handle<Label>) = (ui.get(s, "Grid"), ui.get(s, "Status"));
    ui.clear(grid);
    ui[grid].set_columns(columns);
    for i in 0..columns * LIGHT_ROWS {
        let cell = ui.add(grid, Button::new("").min_size((40.0, 40.0)));
        on(ui, cell, Button::PRESSED, move |ui, _| {
            flip(ui, grid, columns, i);
            ui.state_mut::<LightsOut>().moves += 1;
            let (lit, moves) = (count_lit(ui, grid), ui.state::<LightsOut>().moves);
            ui[status].set_text(match lit {
                0 => format!("Solved! Moves: {moves}"),
                n => format!("Still lit: {n}   Moves: {moves}"),
            });
        });
    }
    // Pressing random cells from the solved position always leaves a puzzle that can be solved.
    while count_lit(ui, grid) == 0 {
        (0..6).for_each(|_| flip(ui, grid, columns, random(columns * LIGHT_ROWS)));
    }
    ui.state_mut::<LightsOut>().moves = 0;
    let lit = count_lit(ui, grid);
    ui[status].set_text(format!("Still lit: {lit}"));
}

fn flip(ui: &mut Ui, grid: Handle<GridContainer>, columns: usize, i: usize) {
    let (x, y) = (i % columns, i / columns);
    let cells = ui.children(grid).to_vec();
    for (j, cell) in cells.into_iter().enumerate() {
        if x.abs_diff(j % columns) + y.abs_diff(j / columns) <= 1 {
            let v = &mut ui.props_mut(cell).variation;
            *v = if v == LIT { "" } else { LIT }.into();
        }
    }
}

fn count_lit(ui: &Ui, grid: Handle<GridContainer>) -> usize {
    ui.children(grid).iter().filter(|c| ui.props(**c).variation == LIT).count()
}

pub fn margin(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                HBoxContainer {
                    Label { text: "Margin" }
                    HSlider { name: "Margin", max: 80.0, value: 24.0, h_expand: true }
                }
                PanelContainer {
                    padding: 0.0, h: Align::Start,
                    MarginContainer { name: "Box", margin: 24.0, Button { name: "Inside", text: "24 pixels on every side" } }
                }
            }
        },
    );
    let (slider, outer): (Handle<HSlider>, Handle<MarginContainer>) = (ui.get(s, "Margin"), ui.get(s, "Box"));
    let inside: Handle<Button> = ui.get(s, "Inside");
    let set = move |ui: &mut Ui, v: f32| {
        ui[slider].set_value(v);
        ui[outer].set_margin(v);
        ui[inside].set_text(format!("{v} pixels on every side"));
    };
    on(ui, slider, HSlider::VALUE_CHANGED, set);
    on(ui, inside, Button::PRESSED, move |ui, _| {
        let v = ui[outer].get_margin();
        set(ui, if v < 80.0 { (v + 8.0).min(80.0) } else { 0.0 });
    });
}

const NOTES: [&str; 4] = [
    "The far dock is under water until Thursday.",
    "Someone left a blue umbrella on the ferry.",
    "Bring exact change. The till is stuck again.",
    "No crossing after dark this week.",
];

pub fn panel(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                HBoxContainer {
                    Button { name: "Add", text: "Add a note", variation: "primary" }
                    Label { text: "Padding" }
                    HSlider { name: "Padding", max: 40.0, value: 12.0, h_expand: true }
                }
                VBoxContainer { name: "Notes" }
            }
        },
    );
    let notes = ui.find(s, "Notes").expect("it was just built");
    let (add, padding): (Handle<Button>, Handle<HSlider>) = (ui.get(s, "Add"), ui.get(s, "Padding"));
    let mut next = NOTES.iter().cycle();
    let mut pin = move |ui: &mut Ui| {
        let text = next.next().copied().unwrap_or_default();
        let room = ui[padding].get_value();
        let note = ui.add(
            notes,
            scene! {
                PanelContainer {
                    padding: room,
                    HBoxContainer {
                        Label { text: text, autowrap: true, h_expand: true, v: Align::Center }
                        Button { name: "Dismiss", text: "Dismiss", variation: "flat", v: Align::Center }
                    }
                }
            },
        );
        let dismiss = ui.get(note, "Dismiss");
        on(ui, dismiss, Button::PRESSED, move |ui, _| ui.remove(note));
    };
    pin(ui);
    pin(ui);
    on(ui, add, Button::PRESSED, move |ui, _| pin(ui));
    on(ui, padding, HSlider::VALUE_CHANGED, move |ui, v| {
        for note in ui.children(notes).to_vec() {
            if let Some(panel) = ui.cast::<PanelContainer>(note) {
                ui[panel].set_padding(v);
            }
        }
    });
}

pub fn center(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                v_expand: true,
                GridContainer {
                    columns: 2,
                    Label { text: "Width" }
                    HSlider { name: "Width", min: 20.0, max: 400.0, value: 160.0, h_expand: true }
                    Label { text: "Height" }
                    HSlider { name: "Height", min: 20.0, max: 200.0, value: 80.0 }
                }
                PanelContainer {
                    v_expand: true, min_size: (0, 230),
                    CenterContainer { ColorRect { name: "Block", color: Color::hex(0x0d6672), min_size: (160, 80) } }
                }
            }
        },
    );
    let (block, width, height): (Handle<ColorRect>, _, _) =
        (ui.get(s, "Block"), ui.get(s, "Width"), ui.get(s, "Height"));
    on(ui, width, HSlider::VALUE_CHANGED, move |ui, v| ui.props_mut(block).min_size.x = v);
    on(ui, height, HSlider::VALUE_CHANGED, move |ui, v| ui.props_mut(block).min_size.y = v);
}

pub fn splits<const VERTICAL: bool>(ui: &mut Ui, page: NodeId) {
    let split = ui.add(page, SplitContainer::<VERTICAL>::new(140.0).v_expand(true).min_size((0.0, 260.0)));
    let first = ui.add(split, scene! { PanelContainer { Label { name: "Size", text: "Drag the handle" } } });
    let second = ui.add(
        split,
        scene! {
            PanelContainer {
                VBoxContainer {
                    Label { text: "Takes whatever is left" }
                    Button { name: "Small", text: "Make the other one small", h: Align::Start }
                    Button { name: "Even", text: "Share evenly", h: Align::Start }
                }
            }
        },
    );
    let size: Handle<Label> = ui.get(first, "Size");
    on(ui, split, SplitContainer::<VERTICAL>::DRAGGED, move |ui, v| ui[size].set_text(format!("{v:.0} px")));
    let (small, even) = (ui.get(second, "Small"), ui.get(second, "Even"));
    let set = move |ui: &mut Ui, v: f32| {
        ui[split].set_split(v);
        ui[size].set_text(format!("{v:.0} px"));
    };
    on(ui, small, Button::PRESSED, move |ui, _| set(ui, 80.0));
    on(ui, even, Button::PRESSED, move |ui, _| {
        let r = ui.rect(split);
        set(ui, ((if VERTICAL { r.h } else { r.w }) / 2.0 - 5.0).round());
    });
}

const ALBUMS: [&str; 9] = [
    "Harbour",
    "Paper boats and other small things",
    "Kites",
    "Low tide",
    "The long way home from the station",
    "Ember",
    "North wall",
    "Quiet machines",
    "Two lamps",
];

pub fn flow(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                HBoxContainer {
                    Label { text: "Narrowest card" }
                    HSlider { name: "Width", min: 60.0, max: 300.0, value: 150.0, h_expand: true }
                    Switch { name: "Even", text: "Fill the row", on: true }
                }
                FlowContainer { name: "Cards", even: true }
            }
        },
    );
    let cards: Handle<FlowContainer> = ui.get(s, "Cards");
    for title in ALBUMS {
        let card = ui.add(cards, PanelContainer::new().min_size((150.0, 0.0)));
        ui.add(card, Label::new(title).ellipsis(true));
    }
    let (width, even) = (ui.get(s, "Width"), ui.get(s, "Even"));
    on(ui, width, HSlider::VALUE_CHANGED, move |ui, w| {
        for card in ui.children(cards).to_vec() {
            ui.props_mut(card).min_size.x = w;
        }
    });
    on(ui, even, Switch::TOGGLED, move |ui, yes| ui[cards].set_even(yes));
}

pub fn scroll(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                v_expand: true,
                HBoxContainer {
                    Button { name: "Top", text: "To the top" }
                    Button { name: "Bottom", text: "To the bottom" }
                    Button { name: "More", text: "Add ten rows" }
                    Label { name: "Ticked", h_expand: true, align: Align::End }
                }
                PanelContainer {
                    v_expand: true,
                    ScrollContainer { name: "Scroll", min_size: (0, 220), VBoxContainer { name: "Rows" } }
                }
                ScrollContainer { horizontal: true, vertical: false, HBoxContainer { name: "Strip" } }
            }
        },
    );
    let (scroll, ticked): (Handle<ScrollContainer>, Handle<Label>) = (ui.get(s, "Scroll"), ui.get(s, "Ticked"));
    let rows = ui.find(s, "Rows").expect("it was just built");
    let count = move |ui: &mut Ui| {
        let all = ui.children(rows);
        let on = all.iter().filter(|r| ui.cast::<CheckBox>(**r).is_some_and(|r| ui[r].get_on())).count();
        let text = format!("{on} of {} ticked", all.len());
        ui[ticked].set_text(text);
    };
    let more = move |ui: &mut Ui| {
        for _ in 0..10 {
            let n = ui.children(rows).len() + 1;
            let row = ui.add(rows, CheckBox::new(format!("Row {n}")));
            on(ui, row, CheckBox::TOGGLED, move |ui, _| count(ui));
        }
        count(ui);
    };
    (0..3).for_each(|_| more(ui));
    let strip = ui.find(s, "Strip").expect("it was just built");
    for title in ALBUMS {
        ui.add(strip, Button::new(title));
    }
    let (top, bottom, add) = (ui.get(s, "Top"), ui.get(s, "Bottom"), ui.get(s, "More"));
    on(ui, top, Button::PRESSED, move |ui, _| ui[scroll].scroll_to(0.0));
    on(ui, bottom, Button::PRESSED, move |ui, _| ui[scroll].scroll_to(f32::MAX));
    on(ui, add, Button::PRESSED, move |ui, _| more(ui));
}

const SIZES: [(&str, u32); 3] = [("Small", 8), ("Medium", 11), ("Large", 14)];
const EXTRAS: [(&str, u32); 4] = [("Mushrooms", 1), ("Olives", 1), ("Goat cheese", 2), ("Smoked trout", 3)];

pub fn tabs(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                TabContainer {
                    name: "Tabs", min_size: (0, 230),
                    VBoxContainer {
                        name: "Size",
                        OptionButton { name: "Pizza", items: SIZES.map(|s| s.0), selected: 1, h: Align::Start }
                    }
                    VBoxContainer {
                        name: "Extras",
                        ..EXTRAS.iter().map(|(e, price)| scene! { CheckBox { name: *e, text: format!("{e}, {price}") } }),
                    }
                    VBoxContainer {
                        name: "Order",
                        Label { name: "Summary", autowrap: true }
                        Label { name: "Price", variation: "heading" }
                    }
                }
                HBoxContainer {
                    align: Align::End,
                    Button { name: "Back", text: "Back" }
                    Button { name: "Next", text: "Next", variation: "primary" }
                }
            }
        },
    );
    let (tabs, pizza): (Handle<TabContainer>, Handle<OptionButton>) = (ui.get(s, "Tabs"), ui.get(s, "Pizza"));
    let (back, next): (Handle<Button>, Handle<Button>) = (ui.get(s, "Back"), ui.get(s, "Next"));
    let (summary, price): (Handle<Label>, Handle<Label>) = (ui.get(s, "Summary"), ui.get(s, "Price"));
    let extras = EXTRAS.map(|(e, _)| ui.get::<CheckBox>(s, e));
    let show = move |ui: &mut Ui| {
        let (size, mut total) = SIZES[ui[pizza].get_selected().unwrap_or(0)];
        let mut with = Vec::new();
        for (handle, (name, cost)) in extras.into_iter().zip(EXTRAS) {
            if ui[handle].get_on() {
                with.push(name.to_lowercase());
                total += cost;
            }
        }
        let with = if with.is_empty() { "no extras".into() } else { with.join(", ") };
        ui[summary].set_text(format!("{size} pizza with {with}"));
        ui[price].set_text(format!("Total: {total}"));
        let at = ui[tabs].get_current();
        ui.set_disabled(back, at == 0);
        ui[next].set_text(if at == 2 { "Start a new order" } else { "Next" });
    };
    show(ui);
    on(ui, tabs, TabContainer::TAB_CHANGED, move |ui, _| show(ui));
    on(ui, pizza, OptionButton::ITEM_SELECTED, move |ui, _| show(ui));
    for e in extras {
        on(ui, e, CheckBox::TOGGLED, move |ui, _| show(ui));
    }
    on(ui, back, Button::PRESSED, move |ui, _| {
        let at = ui[tabs].get_current();
        ui[tabs].set_current(at.saturating_sub(1));
        show(ui);
    });
    on(ui, next, Button::PRESSED, move |ui, _| {
        let at = ui[tabs].get_current();
        if at == 2 {
            extras.iter().for_each(|e| ui[*e].set_on(false));
            ui[pizza].set_selected(1);
        }
        ui[tabs].set_current((at + 1) % 3);
        show(ui);
    });
}
