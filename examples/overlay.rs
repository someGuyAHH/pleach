//! Anchored panels over a picture, the way a game would lay out its interface.

use pleach::prelude::*;

#[path = "shared/art.rs"]
mod art;

pub fn build(ui: &mut Ui) {
    let root = ui.root();
    let scene = ui.add(
        root,
        scene! {
            Control {
                TextureRect { texture: art::dusk(), anchor: Anchor::FullRect }
                PanelContainer {
                    anchor: Anchor::TopLeft, anchor_margin: 16.0,
                    GridContainer {
                        columns: 2,
                        Label { text: "Health" }
                        ProgressBar { value: 72.0, min_size: (130, 0), v: Align::Center }
                        Label { text: "Stamina" }
                        ProgressBar { value: 45.0, min_size: (130, 0), v: Align::Center }
                    }
                }
                Button { text: "Pause", anchor: Anchor::TopRight, anchor_margin: 16.0 }
                VBoxContainer {
                    anchor: Anchor::CenterRight, anchor_margin: 16.0,
                    Button { text: "Map" }
                    Button { text: "Bag" }
                    Button { text: "Journal" }
                }
                PanelContainer {
                    anchor: Anchor::BottomWide, anchor_margin: 16.0,
                    VBoxContainer {
                        Label { text: "Ferry keeper", variation: "heading" }
                        Label {
                            name: "Line", autowrap: true,
                            text: "The river is high tonight. I can take you across, but the far dock is under water and you will have to wade the last few steps.",
                        }
                        HBoxContainer {
                            align: Align::End,
                            Button { name: "Ask", text: "Ask about the toll" }
                            Button { name: "Board", text: "Board the ferry", variation: "primary" }
                        }
                    }
                }
            }
        },
    );
    let line: Handle<Label> = ui.get(scene, "Line");
    let (ask, board): (Handle<Button>, Handle<Button>) = (ui.get(scene, "Ask"), ui.get(scene, "Board"));
    ui.connect(ask, Button::PRESSED, move |ui, _| ui[line].set_text("Two coins, or a story I have not heard."));
    ui.connect(board, Button::PRESSED, move |ui, _| ui[line].set_text("Mind the gap. It moves."));
}

#[allow(dead_code)]
fn main() -> pleach::Result {
    App::new("Game overlay").size(720, 480).run(build)
}
