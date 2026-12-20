//! Every built-in widget, and a menu to try the themes.

use pleach::prelude::*;

pub fn build(ui: &mut Ui) {
    let layers = ["Terrain", "Water", "Props", "Lights", "Sounds", "Triggers", "Paths", "Spawns", "Cameras", "Notes"];
    let root = ui.root();
    let scene = ui.add(
        root,
        scene! {
            MarginContainer {
                VBoxContainer {
                    HBoxContainer {
                        Label { text: "Theme" }
                        OptionButton { name: "Look", items: ["Ledger", "Petrol", "Brick", "Pebble", "Ember"], selected: 0 }
                        OptionButton { name: "Mode", items: ["Follow system", "Light", "Dark"], selected: 0 }
                    }
                    TabContainer {
                        name: "Tabs", v_expand: true,
                        VBoxContainer {
                            name: "Buttons",
                            HBoxContainer {
                                Button { text: "Default" }
                                Button { text: "Primary", variation: "primary" }
                                Button { text: "Flat", variation: "flat" }
                                Button { text: "Disabled", disabled: true }
                            }
                            HSeparator {}
                            CheckBox { text: "Check box", on: true }
                            CheckBox { text: "Disabled check box", disabled: true }
                            Switch { text: "Switch", on: true }
                            OptionButton { items: ["Left", "Center", "Right"], selected: 0, h: Align::Start }
                        }
                        VBoxContainer {
                            name: "Values",
                            GridContainer {
                                columns: 2,
                                Label { text: "Slider" }
                                HSlider { name: "Slider", value: 64.0, h_expand: true }
                                Label { text: "Spin box" }
                                SpinBox { name: "Spin", value: 64.0 }
                                Label { text: "Progress" }
                                ProgressBar { name: "Bar", value: 64.0, v: Align::Center }
                            }
                            HSeparator {}
                            Label { text: "Stretch ratios 1, 2 and 3", variation: "muted" }
                            HBoxContainer {
                                Button { text: "1", h_expand: true }
                                Button { text: "2", h_expand: true, stretch_ratio: 2.0 }
                                Button { text: "3", h_expand: true, stretch_ratio: 3.0 }
                            }
                            HBoxContainer {
                                v_expand: true,
                                VSlider { value: 30.0 }
                                VSlider { value: 60.0 }
                                VSeparator {}
                                ColorRect { color: Color::hex(0x0d6672), min_size: (80, 40), v: Align::Center }
                            }
                        }
                        VBoxContainer {
                            name: "Text",
                            Label { text: "Heading label", variation: "heading" }
                            Label {
                                autowrap: true,
                                text: "A wrapping label asks for more height as it gets narrower, so containers below it move down.",
                            }
                            LineEdit { text: "Editable text" }
                            LineEdit { text: "Read only", read_only: true }
                            TextEdit { name: "Notes", text: "First line\nSecond line", v_expand: true }
                        }
                        VSplitContainer {
                            name: "Lists", split: 170.0,
                            HBoxContainer {
                                ItemList {
                                    items: ["Forest", "Harbour", "Mill", "Quarry", "Station", "Village"],
                                    selected: 2, h_expand: true,
                                }
                                ScrollContainer {
                                    h_expand: true,
                                    VBoxContainer {
                                        ..layers.iter().enumerate().map(|(i, t)| scene! { CheckBox { text: *t, on: i % 3 == 0 } }),
                                    }
                                }
                            }
                            PanelContainer {
                                CenterContainer { Label { text: "Drag the handle above", variation: "muted" } }
                            }
                        }
                    }
                }
            }
        },
    );

    let (slider, spin): (Handle<HSlider>, Handle<SpinBox>) = (ui.get(scene, "Slider"), ui.get(scene, "Spin"));
    let bar: Handle<ProgressBar> = ui.get(scene, "Bar");
    ui.connect(slider, HSlider::VALUE_CHANGED, move |ui, v| {
        ui[spin].set_value(v);
        ui[bar].set_value(v);
    });
    ui.connect(spin, SpinBox::VALUE_CHANGED, move |ui, v| {
        ui[slider].set_value(v);
        ui[bar].set_value(v);
    });

    let (look, mode): (Handle<OptionButton>, Handle<OptionButton>) = (ui.get(scene, "Look"), ui.get(scene, "Mode"));
    for menu in [look, mode] {
        ui.connect(menu, OptionButton::ITEM_SELECTED, move |ui, _| {
            let theme = match ui[look].get_selected() {
                Some(1) => Theme::petrol(),
                Some(2) => Theme::brick(),
                Some(3) => Theme::pebble(),
                Some(4) => Theme::ember(),
                _ => Theme::ledger(),
            };
            let mode = match ui[mode].get_selected() {
                Some(1) => ColorMode::Light,
                Some(2) => ColorMode::Dark,
                _ => ColorMode::System,
            };
            ui.set_theme(theme.mode(mode));
        });
    }
}

#[allow(dead_code)]
fn main() -> pleach::Result {
    App::new("Widget gallery").size(720, 520).run(build)
}
