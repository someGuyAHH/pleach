//! Nodes that show something. They send no signals themselves, so other nodes change them.

use std::time::Duration;

use pleach::prelude::*;

use super::{art, on, waves};

pub fn label(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                GridContainer {
                    columns: 2,
                    Label { text: "Text" }
                    LineEdit { name: "Text", text: "Wrap me and drag the window narrower. I will ask for more height and push everything below me down.", h_expand: true }
                    Label { text: "Variation" }
                    OptionButton { name: "Variation", items: ["None", "heading", "muted"], selected: 0 }
                    Label { text: "Align" }
                    OptionButton { name: "Align", items: ["Start", "Center", "End"], selected: 0 }
                    Label { text: "Font size" }
                    HSlider { name: "Size", min: 10.0, max: 48.0, value: 16.0 }
                }
                HBoxContainer {
                    Switch { name: "Wrap", text: "Wrap long lines", on: true }
                    Switch { name: "Ellipsis", text: "End in … when there is no room", on: true }
                }
                PanelContainer { Label { name: "Sample", autowrap: true, ellipsis: true } }
                Label { text: "This line sits below it.", variation: "muted" }
            }
        },
    );
    let sample: Handle<Label> = ui.get(s, "Sample");
    let (text, variation, align): (Handle<LineEdit>, _, _) =
        (ui.get(s, "Text"), ui.get(s, "Variation"), ui.get(s, "Align"));
    let (size, wrap): (Handle<HSlider>, _) = (ui.get(s, "Size"), ui.get(s, "Wrap"));
    let start = ui[text].get_text().to_owned();
    ui[sample].set_text(start);
    on(ui, text, LineEdit::TEXT_CHANGED, move |ui, t| ui[sample].set_text(t));
    on(ui, variation, OptionButton::ITEM_SELECTED, move |ui, i| {
        let p = ui.props_mut(sample);
        p.variation = ["", "heading", "muted"][i].into();
        // The variation brings its own size, so let go of the one from the slider.
        p.style.font_size = None;
        ui[size].set_value(if i == 1 { 22.0 } else { 16.0 });
    });
    on(ui, align, OptionButton::ITEM_SELECTED, move |ui, i| {
        ui[sample].set_align([Align::Start, Align::Center, Align::End][i]);
    });
    on(ui, size, HSlider::VALUE_CHANGED, move |ui, v| ui.props_mut(sample).style.font_size = Some(v));
    on(ui, wrap, Switch::TOGGLED, move |ui, yes| ui[sample].set_autowrap(yes));
    let ellipsis: Handle<Switch> = ui.get(s, "Ellipsis");
    on(ui, ellipsis, Switch::TOGGLED, move |ui, yes| ui[sample].set_ellipsis(yes));
}

const PLAY: Icon = Icon::path("M8 5v14l11-7z", 24.0);
const PAUSE: Icon = Icon::path("M6 5h4v14h-4z M14 5h4v14h-4z", 24.0);
const BACK: Icon = Icon::path("M5 5h3v14h-3z M19 5v14l-10-7z", 24.0);
const NEXT: Icon = Icon::path("M5 5l10 7-10 7z M16 5h3v14h-3z", 24.0);

pub fn icon_rect(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                IconRect { name: "Icon", icon: PLAY, h: Align::Start }
                HBoxContainer {
                    Button { name: "Back", icon: BACK, tooltip: "Back" }
                    Button { name: "Play", text: "Play", icon: PLAY, variation: "primary" }
                    Button { name: "Next", icon: NEXT, tooltip: "Next" }
                }
                HBoxContainer {
                    Label { text: "Size" }
                    HSlider { name: "Size", min: 16.0, max: 160.0, value: 64.0, h_expand: true }
                }
                Switch { name: "Muted", text: "Quieter colour" }
            }
        },
    );
    let icon: Handle<IconRect> = ui.get(s, "Icon");
    let play: Handle<Button> = ui.get(s, "Play");
    ui.props_mut(icon).min_size = vec2(64.0, 64.0);
    on(ui, play, Button::PRESSED, move |ui, _| {
        let (text, next) = if ui[play].get_icon() == Some(PLAY) { ("Pause", PAUSE) } else { ("Play", PLAY) };
        ui[play].set_text(text);
        ui[play].set_icon(next);
        ui[icon].set_icon(next);
    });
    for (name, shown) in [("Back", BACK), ("Next", NEXT)] {
        let button = ui.get(s, name);
        on(ui, button, Button::PRESSED, move |ui, _| ui[icon].set_icon(shown));
    }
    let (size, muted) = (ui.get(s, "Size"), ui.get(s, "Muted"));
    on(ui, size, HSlider::VALUE_CHANGED, move |ui, v| ui.props_mut(icon).min_size = vec2(v, v));
    on(ui, muted, Switch::TOGGLED, move |ui, yes| {
        ui.props_mut(icon).variation = if yes { "muted" } else { "" }.into();
    });
}

#[derive(Default)]
struct Download(Option<TimerId>);

pub fn progress_bar(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                ProgressBar { name: "Bar" }
                Label { name: "Status", text: "Not started" }
                HBoxContainer {
                    Label { text: "Speed" }
                    HSlider { name: "Speed", min: 1.0, max: 50.0, value: 15.0, h_expand: true }
                    Button { name: "Go", text: "Start", variation: "primary" }
                    Button { name: "Reset", text: "Reset" }
                }
            }
        },
    );
    ui.insert_state(Download::default());
    let (bar, status): (Handle<ProgressBar>, Handle<Label>) = (ui.get(s, "Bar"), ui.get(s, "Status"));
    let (speed, go): (Handle<HSlider>, Handle<Button>) = (ui.get(s, "Speed"), ui.get(s, "Go"));
    let stop = move |ui: &mut Ui, button: &str, text: String| {
        if let Some(job) = ui.state_mut::<Download>().0.take() {
            ui.cancel(job);
        }
        ui[go].set_text(button);
        ui[status].set_text(text);
    };
    on(ui, go, Button::PRESSED, move |ui, _| {
        if ui.state::<Download>().0.is_some() {
            let text = format!("Paused at {:.0}%", ui[bar].get_value());
            return stop(ui, "Continue", text);
        }
        if ui[bar].get_value() >= 100.0 {
            ui[bar].set_value(0.0);
        }
        ui[go].set_text("Pause");
        let job = ui.every(Duration::from_millis(50), move |ui| {
            let done = (ui[bar].get_value() + ui[speed].get_value() * 0.05).min(100.0);
            ui[bar].set_value(done);
            ui[status].set_text(format!("{done:.0}%"));
            if done >= 100.0 {
                stop(ui, "Start again", "Finished".into());
            }
            done < 100.0
        });
        ui.state_mut::<Download>().0 = Some(job);
    });
    on(ui, speed, HSlider::VALUE_CHANGED, |_, _| {});
    let reset = ui.get(s, "Reset");
    on(ui, reset, Button::PRESSED, move |ui, _| {
        ui[bar].set_value(0.0);
        stop(ui, "Start", "Not started".into());
    });
}

pub fn texture_rect(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                GridContainer {
                    columns: 2,
                    Label { text: "Picture" }
                    OptionButton {
                        name: "Picture", selected: 0,
                        items: ["River at dusk", "Brick wall", "Oak planks", "Roof tiles", "Pond water", "Cobble path", "A large JPEG"],
                    }
                    Label { text: "Fit" }
                    OptionButton { name: "Fit", items: ["Cover", "Contain", "Stretch"], selected: 0 }
                    Label { text: "Width" }
                    HSlider { name: "Width", min: 40.0, max: 600.0, value: 360.0, h_expand: true }
                    Label { text: "Height" }
                    HSlider { name: "Height", min: 40.0, max: 400.0, value: 220.0 }
                    Label { text: "Corners" }
                    HSlider { name: "Corners", max: 60.0 }
                }
                PanelContainer {
                    padding: 2.0, h: Align::Start,
                    TextureRect { name: "Frame", min_size: (360, 220) }
                }
            }
        },
    );
    let frame: Handle<TextureRect> = ui.get(s, "Frame");
    let mut pictures = vec![art::dusk()];
    pictures.extend(art::textures());
    ui[frame].set_texture(pictures[0].clone());
    let (picture, fit) = (ui.get(s, "Picture"), ui.get(s, "Fit"));
    on(ui, picture, OptionButton::ITEM_SELECTED, move |ui, i| match pictures.get(i) {
        Some(p) => ui[frame].set_texture(p.clone()),
        None => ui[frame].set_source(large_jpeg()),
    });
    on(ui, frame, TextureRect::LOADED, |_, _| {});
    on(ui, fit, OptionButton::ITEM_SELECTED, move |ui, i| {
        ui[frame].set_fit([ImageFit::Cover, ImageFit::Contain, ImageFit::Stretch][i]);
    });
    let corners = ui.get(s, "Corners");
    on(ui, corners, HSlider::VALUE_CHANGED, move |ui, v| ui[frame].set_radius(v));
    let (width, height) = (ui.get(s, "Width"), ui.get(s, "Height"));
    on(ui, width, HSlider::VALUE_CHANGED, move |ui, v| ui.props_mut(frame).min_size.x = v);
    on(ui, height, HSlider::VALUE_CHANGED, move |ui, v| ui.props_mut(frame).min_size.y = v);
}

/// A photo-sized file, made on the spot. Both that and reading it happen on another thread.
fn large_jpeg() -> ImageSource {
    ImageSource::read("large jpeg", || {
        let picture = image::RgbImage::from_fn(3000, 2000, |x, y| {
            let (x, y) = (x as f32 / 3000.0, y as f32 / 2000.0);
            let ring = ((x - 0.5).hypot((y - 0.5) / 1.5) * 60.0).sin() * 0.5 + 0.5;
            image::Rgb([(x * 255.0) as u8, (ring * 200.0) as u8, (y * 255.0) as u8])
        });
        let mut file = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut file, image::ImageFormat::Jpeg)?;
        Ok(file.into_inner())
    })
}

pub fn gl_view(ui: &mut Ui, page: NodeId) {
    let clock = waves::Clock::default();
    let view = ui.add(page, GlView::new(waves::Waves::new(clock.clone())).min_size((0.0, 260.0)));
    let s = ui.add(
        page,
        scene! {
            GridContainer {
                columns: 2,
                Label { text: "Speed" }
                HSlider { name: "Speed", max: 4.0, step: 0.1, value: 1.0, h_expand: true }
                Label { text: "Height" }
                HSlider { name: "Height", min: 40.0, max: 400.0, value: 260.0 }
            }
        },
    );
    let (speed, height): (Handle<HSlider>, Handle<HSlider>) = (ui.get(s, "Speed"), ui.get(s, "Height"));
    on(ui, view, GlView::FAILED, |_, _| {});
    on(ui, speed, HSlider::VALUE_CHANGED, |_, _| {});
    on(ui, height, HSlider::VALUE_CHANGED, move |ui, v| ui.props_mut(view).min_size.y = v);
    const FRAME: Duration = Duration::from_millis(16);
    ui.every(FRAME, move |ui| {
        let step = FRAME.as_secs_f32() * ui[speed].get_value();
        if step > 0.0 && ui.is_shown(view) {
            clock.advance(step);
            ui.redraw_view(view);
        }
        true
    });
}

pub fn color_rect(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                ColorRect { name: "Color", min_size: (0, 120) }
                GridContainer {
                    columns: 2,
                    Label { text: "Red" }
                    HSlider { name: "Red", max: 255.0, h_expand: true }
                    Label { text: "Green" }
                    HSlider { name: "Green", max: 255.0 }
                    Label { text: "Blue" }
                    HSlider { name: "Blue", max: 255.0 }
                    Label { text: "Code" }
                    LineEdit { name: "Code" }
                }
                Label { name: "Advice" }
            }
        },
    );
    let (rect, code, advice): (Handle<ColorRect>, Handle<LineEdit>, Handle<Label>) =
        (ui.get(s, "Color"), ui.get(s, "Code"), ui.get(s, "Advice"));
    let channels = ["Red", "Green", "Blue"].map(|c| ui.get::<HSlider>(s, c));
    let show = move |ui: &mut Ui, c: Color| {
        ui[rect].set_color(c);
        for (slider, v) in channels.into_iter().zip([c.r, c.g, c.b]) {
            ui[slider].set_value(v as f32);
        }
        ui[code].set_text(format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b));
        let (black, white) = (c.contrast(Color::BLACK), c.contrast(Color::WHITE));
        let best = if black > white { "Black" } else { "White" };
        ui[advice].set_text(format!("{best} text is easier to read on it, at a contrast of {:.1}", black.max(white)));
    };
    show(ui, Color::hex(0x0d6672));
    for slider in channels {
        on(ui, slider, HSlider::VALUE_CHANGED, move |ui, _| {
            let [r, g, b] = channels.map(|c| ui[c].get_value() as u8);
            show(ui, Color::rgb(r, g, b));
        });
    }
    on(ui, code, LineEdit::SUBMITTED, move |ui, text| {
        let digits = text.trim().trim_start_matches('#');
        match u32::from_str_radix(digits, 16) {
            Ok(v) if digits.len() == 6 => show(ui, Color::hex(v)),
            _ => ui[advice].set_text("A code has six digits from 0 to f"),
        }
    });
}

pub fn h_separator(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                HBoxContainer {
                    LineEdit { name: "Line", placeholder: "What happened?", h_expand: true }
                    Button { name: "Undo", text: "Remove the last line" }
                }
                VBoxContainer {
                    name: "Journal",
                    Label { text: "Rowed out before breakfast.", autowrap: true }
                }
            }
        },
    );
    let (line, undo): (Handle<LineEdit>, Handle<Button>) = (ui.get(s, "Line"), ui.get(s, "Undo"));
    let journal = ui.find(s, "Journal").expect("it was just built");
    let write = move |ui: &mut Ui, text: &str| {
        ui.add(journal, HSeparator::default());
        ui.add(journal, Label::new(text).autowrap(true));
        ui.set_disabled(undo, false);
    };
    write(ui, "The net came up empty, twice.");
    on(ui, line, LineEdit::SUBMITTED, move |ui, text| {
        if !text.trim().is_empty() {
            write(ui, text.trim());
            ui[line].set_text("");
        }
    });
    on(ui, undo, Button::PRESSED, move |ui, _| {
        let lines = ui.children(journal).to_vec();
        for node in lines.iter().skip(1).rev().take(2) {
            ui.remove(*node);
        }
        ui.set_disabled(undo, lines.len() <= 3);
    });
}

/// A button in the toolbar and what it does to the text.
type Tool = (&'static str, fn(&mut Ui, Handle<Label>));

pub fn v_separator(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                HBoxContainer {
                    name: "Tools",
                    Button { name: "Smaller", text: "A−", tooltip: "Smaller", variation: "flat" }
                    Button { name: "Larger", text: "A+", tooltip: "Larger", variation: "flat" }
                    VSeparator {}
                    Button { name: "Left", text: "Left", variation: "flat" }
                    Button { name: "Middle", text: "Middle", variation: "flat" }
                    Button { name: "Right", text: "Right", variation: "flat" }
                    VSeparator {}
                    Button { name: "Bold", text: "Bold", variation: "flat" }
                }
                PanelContainer { Label { name: "Sample", text: "The quick brown fox" } }
                Switch { name: "Lines", text: "Show the separators", on: true }
            }
        },
    );
    let sample: Handle<Label> = ui.get(s, "Sample");
    let tools: [Tool; 6] = [
        ("Smaller", |ui, l| resize(ui, l, -4.0)),
        ("Larger", |ui, l| resize(ui, l, 4.0)),
        ("Left", |ui, l| ui[l].set_align(Align::Start)),
        ("Middle", |ui, l| ui[l].set_align(Align::Center)),
        ("Right", |ui, l| ui[l].set_align(Align::End)),
        ("Bold", |ui, l| {
            let bold = &mut ui.props_mut(l).style.bold;
            *bold = Some(!bold.unwrap_or(false));
        }),
    ];
    for (name, act) in tools {
        let button = ui.get(s, name);
        on(ui, button, Button::PRESSED, move |ui, _| act(ui, sample));
    }
    let lines = ui.get(s, "Lines");
    on(ui, lines, Switch::TOGGLED, move |ui, yes| {
        let tools = ui.find(s, "Tools").expect("it was just built");
        for node in ui.children(tools).to_vec() {
            if ui.cast::<VSeparator>(node).is_some() {
                ui.props_mut(node).visible = yes;
            }
        }
    });
}

fn resize(ui: &mut Ui, label: Handle<Label>, by: f32) {
    let size = &mut ui.props_mut(label).style.font_size;
    *size = Some((size.unwrap_or(16.0) + by).clamp(8.0, 48.0));
}
