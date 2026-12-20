//! Looks to play with: a theme and a shader, both written as text.

use pleach::prelude::*;

use super::on;

const THEME: &str = "base = ember
radius = 6

[button]
padding = 0 20

[button:hover]
fill = mix(raised, accent, 30%)

[panel]
gradient = raised, mix(raised, accent, 12%)
shadow = fade(black, 30%) 0 3 12
";

const SHADER: &str = "uniform vec3 tint;
uniform float amount;

vec4 paint(vec2 uv, vec4 base) {
    float x = uv.x * size.x / 60.0;
    float wave = sin(x + time) * sin(x * 0.6 - time * 1.3);
    float glow = exp(-abs(uv.y - 0.5 - wave * 0.3) * 7.0);
    return vec4(mix(base.rgb, tint, glow * amount), base.a);
}
";

pub fn themes(ui: &mut Ui, page: NodeId) {
    let s = ui.add(
        page,
        scene! {
            HBoxContainer {
                v_expand: true, min_size: (0, 320),
                PanelContainer {
                    name: "Sample", h_expand: true,
                    VBoxContainer {
                        Label { text: "A sample", variation: "heading" }
                        Label { text: "Only this side uses the theme.", variation: "muted" }
                        LineEdit { name: "Field", placeholder: "Find a song" }
                        ItemList { name: "Songs", items: ["Paper Harbour", "Quiet Machines", "Glass River"], selected: 1 }
                        HSlider { name: "Volume", max: 100.0, value: 40.0 }
                        ProgressBar { max: 100.0, value: 60.0 }
                        HBoxContainer {
                            CheckBox { name: "Loop", text: "Loop", on: true }
                            Switch { name: "Shuffle", text: "Shuffle", on: true }
                        }
                        HBoxContainer {
                            Button { name: "Play", text: "Play", variation: "primary" }
                            Button { name: "Queue", text: "Add to queue" }
                        }
                    }
                }
                VBoxContainer {
                    h_expand: true,
                    TextEdit { name: "Text", text: THEME, v_expand: true }
                    Label { name: "Problem", autowrap: true }
                }
            }
        },
    );
    let sample = ui.find(s, "Sample").expect("it was just built");
    let (edit, problem): (Handle<TextEdit>, Handle<Label>) = (ui.get(s, "Text"), ui.get(s, "Problem"));
    let apply = move |ui: &mut Ui, text: &str| {
        let message = match Theme::parse(text) {
            Ok(theme) => {
                ui.set_theme_for(sample, theme);
                String::new()
            }
            // The last good one stays.
            Err(e) => e.to_string(),
        };
        ui[problem].set_text(message);
    };
    apply(ui, THEME);
    on(ui, edit, TextEdit::TEXT_CHANGED, move |ui, _| {
        let text = ui[edit].get_text().to_string();
        apply(ui, &text);
    });
    let (play, queue) = (ui.get(s, "Play"), ui.get(s, "Queue"));
    on(ui, play, Button::PRESSED, |_, _| {});
    on(ui, queue, Button::PRESSED, |_, _| {});
}

pub fn shaders(ui: &mut Ui, page: NodeId) {
    let shader = Shader::new(SHADER);
    let tint = ui.theme().palette.accent;
    let look = {
        let shader = shader.clone();
        move |amount: f32| StyleOverride {
            material: Some(Material::new(&shader).set("tint", tint).set("amount", amount)),
            radius: Some(10.0.into()),
            ..StyleOverride::default()
        }
    };
    let s = ui.add(
        page,
        scene! {
            VBoxContainer {
                v_expand: true,
                PanelContainer {
                    name: "Banner", min_size: (0, 110), style: look(0.8),
                    Label { text: "Paper Harbour", variation: "heading" }
                }
                HBoxContainer {
                    Label { text: "amount" }
                    HSlider { name: "Amount", max: 1.0, step: 0.01, value: 0.8, h_expand: true }
                }
                TextEdit { name: "Text", text: SHADER, v_expand: true, min_size: (0, 200) }
                Label { name: "Problem", autowrap: true }
            }
        },
    );
    let banner = ui.find(s, "Banner").expect("it was just built");
    let (edit, problem): (Handle<TextEdit>, Handle<Label>) = (ui.get(s, "Text"), ui.get(s, "Problem"));
    let amount: Handle<HSlider> = ui.get(s, "Amount");
    on(ui, amount, HSlider::VALUE_CHANGED, move |ui, v| ui.props_mut(banner).style = look(v));
    ui.on_shader_error(move |ui, _, message| ui[problem].set_text(message));
    on(ui, edit, TextEdit::TEXT_CHANGED, move |ui, _| {
        let text = ui[edit].get_text().to_string();
        ui[problem].set_text("");
        ui.set_shader(&shader, text);
    });
}
