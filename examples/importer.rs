//! A small desktop tool: a filtered file list, a form, and a job with a progress bar.

use std::time::Duration;

use pleach::prelude::*;

#[path = "shared/art.rs"]
mod art;

struct File {
    name: &'static str,
    info: &'static str,
    texture: Texture,
}

/// What the program knows, separate from the interface.
struct Importer {
    files: Vec<File>,
    /// Which files the list shows, as indices into `files`.
    shown: Vec<usize>,
    job: Option<TimerId>,
}

pub fn build(ui: &mut Ui) {
    let about = [
        ("brick_wall.png", "512 × 512, 412 KB"),
        ("oak_planks.png", "1024 × 1024, 1.3 MB"),
        ("roof_tiles.png", "512 × 512, 388 KB"),
        ("pond_water.png", "256 × 256, 96 KB"),
        ("cobble_path.png", "1024 × 512, 704 KB"),
    ];
    let files: Vec<_> =
        about.into_iter().zip(art::textures()).map(|((name, info), texture)| File { name, info, texture }).collect();

    let root = ui.root();
    let scene = ui.add(
        root,
        scene! {
            HSplitContainer {
                split: 210.0,
                MarginContainer {
                    VBoxContainer {
                        LineEdit { name: "Filter", placeholder: "Filter files" }
                        ItemList { name: "Files", items: files.iter().map(|f| f.name), selected: 0, v_expand: true }
                    }
                }
                MarginContainer {
                    VBoxContainer {
                        HBoxContainer {
                            TextureRect { name: "Preview", min_size: (88, 88) }
                            VBoxContainer {
                                h_expand: true, v: Align::Center,
                                Label { name: "Title", variation: "heading" }
                                Label { name: "Info", variation: "muted" }
                            }
                        }
                        HSeparator {}
                        GridContainer {
                            columns: 2,
                            Label { text: "Filter mode" }
                            OptionButton {
                                name: "Mode", h_expand: true,
                                items: ["Nearest", "Linear", "Linear with mipmaps"], selected: 1,
                            }
                            Label { text: "Largest side" }
                            SpinBox { name: "MaxSize", max: 8192.0, step: 256.0, value: 1024.0, h_expand: true }
                            Label { text: "Quality" }
                            HSlider { name: "Quality", value: 70.0, h_expand: true }
                        }
                        CheckBox { name: "Mipmaps", text: "Generate mipmaps", on: true }
                        CheckBox { name: "Alpha", text: "Premultiply alpha", tooltip: "Multiplies colours by their opacity, which avoids dark edges" }
                        Control { v_expand: true }
                        ProgressBar { name: "Progress" }
                        HBoxContainer {
                            Button { name: "Reset", text: "Reset", variation: "flat" }
                            Control { h_expand: true }
                            Button { name: "Cancel", text: "Cancel", disabled: true }
                            Button { name: "Import", text: "Import", variation: "primary" }
                        }
                    }
                }
            }
        },
    );
    ui.insert_state(Importer { shown: (0..files.len()).collect(), files, job: None });
    show_file(ui, scene, 0);

    let filter: Handle<LineEdit> = ui.get(scene, "Filter");
    let list: Handle<ItemList> = ui.get(scene, "Files");
    ui.connect(filter, LineEdit::TEXT_CHANGED, move |ui, text| {
        let current = ui[list].get_selected().map(|i| ui.state::<Importer>().shown[i]);
        ui.with_state(|ui, s: &mut Importer| {
            s.shown = (0..s.files.len()).filter(|i| s.files[*i].name.contains(&text.to_lowercase())).collect();
            ui[list].set_items(s.shown.iter().map(|i| s.files[*i].name));
            ui[list].set_selected(s.shown.iter().position(|i| Some(*i) == current));
        });
    });
    ui.connect(list, ItemList::ITEM_SELECTED, move |ui, i| {
        let file = ui.state::<Importer>().shown[i];
        show_file(ui, scene, file);
    });

    for (name, action) in [("Import", start as fn(&mut Ui, NodeId)), ("Cancel", stop), ("Reset", reset)] {
        let button: Handle<Button> = ui.get(scene, name);
        ui.connect(button, Button::PRESSED, move |ui, _| action(ui, scene));
    }
}

fn show_file(ui: &mut Ui, scene: NodeId, file: usize) {
    let (title, info): (Handle<Label>, Handle<Label>) = (ui.get(scene, "Title"), ui.get(scene, "Info"));
    let preview: Handle<TextureRect> = ui.get(scene, "Preview");
    ui.with_state(|ui, s: &mut Importer| {
        let f = &s.files[file];
        ui[title].set_text(f.name);
        ui[info].set_text(f.info);
        ui[preview].set_texture(f.texture.clone());
    });
}

/// Pretends to work, one percent at a time.
fn start(ui: &mut Ui, scene: NodeId) {
    stop(ui, scene);
    let bar: Handle<ProgressBar> = ui.get(scene, "Progress");
    let cancel: Handle<Button> = ui.get(scene, "Cancel");
    ui.set_disabled(cancel, false);
    let job = ui.every(Duration::from_millis(20), move |ui| {
        let done = ui[bar].get_value() + 1.0;
        ui[bar].set_value(done);
        if done >= 100.0 {
            ui.set_disabled(cancel, true);
        }
        done < 100.0
    });
    ui.state_mut::<Importer>().job = Some(job);
}

fn stop(ui: &mut Ui, scene: NodeId) {
    if let Some(job) = ui.state_mut::<Importer>().job.take() {
        ui.cancel(job);
    }
    let (bar, cancel): (Handle<ProgressBar>, Handle<Button>) = (ui.get(scene, "Progress"), ui.get(scene, "Cancel"));
    ui[bar].set_value(0.0);
    ui.set_disabled(cancel, true);
}

fn reset(ui: &mut Ui, scene: NodeId) {
    let mode: Handle<OptionButton> = ui.get(scene, "Mode");
    let size: Handle<SpinBox> = ui.get(scene, "MaxSize");
    let quality: Handle<HSlider> = ui.get(scene, "Quality");
    ui[mode].set_selected(1);
    ui[size].set_value(1024.0);
    ui[quality].set_value(70.0);
    for (name, on) in [("Mipmaps", true), ("Alpha", false)] {
        let check: Handle<CheckBox> = ui.get(scene, name);
        ui[check].set_on(on);
    }
}

#[allow(dead_code)]
fn main() -> pleach::Result {
    App::new("Import textures").size(720, 480).run(build)
}
