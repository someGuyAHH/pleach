//! The smallest useful program.

use pleach::prelude::*;

pub fn build(ui: &mut Ui) {
    let root = ui.root();
    let center = ui.add(root, CenterContainer);
    let column = ui.add(center, VBoxContainer::new());
    let label = ui.add(column, Label::new("Not pressed yet").align(Align::Center));
    let button = ui.add(column, Button::new("Press me").variation("primary"));

    let mut count = 0;
    ui.connect(button, Button::PRESSED, move |ui, _| {
        count += 1;
        ui[label].set_text(format!("Pressed {count} times"));
    });
}

#[allow(dead_code)]
fn main() -> pleach::Result {
    App::new("Hello").size(400, 200).run(build)
}
