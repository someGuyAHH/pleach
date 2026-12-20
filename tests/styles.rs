//! What styles change about layout and drawing.

use std::time::Duration;

use pleach::{prelude::*, testing::Harness};

/// A window whose theme changes one part, and only that.
fn themed(part: Part, f: impl Fn(&mut Style) + 'static) -> Harness {
    let mut t = Harness::new(400.0, 300.0);
    let theme = Theme::ledger().variation("own", move |_, p, _, s| {
        if p == part {
            f(s);
        }
    });
    t.ui.set_theme(theme);
    t
}

fn size(t: &mut Harness, node: impl Into<NodeId>) -> Vec2 {
    t.rect(node).size()
}

/// The size of the same widget without and with the variation, side by side in a corner.
fn sizes<W: Widget + Clone>(t: &mut Harness, w: W) -> (Vec2, Vec2) {
    let root = t.ui.root();
    let row = t.ui.add(root, HBoxContainer::new().anchor(Anchor::TopLeft, 0.0));
    let a = t.ui.add(row, w.clone().v(Align::Start));
    let b = t.ui.add(row, w.variation("own").v(Align::Start));
    (size(t, a), size(t, b))
}

fn boxes(t: &mut Harness) -> Vec<Shape> {
    t.ui.paint().items.iter().map(|i| i.shape.clone()).filter(|s| matches!(s, Shape::Box { .. })).collect()
}

#[test]
fn padding_makes_room_around_text() {
    let wide = |s: &mut Style| s.padding = Sides::new(20.0, 12.0, 30.0, 12.0);
    let mut t = themed(Part::Button, wide);
    let (a, b) = sizes(&mut t, Button::new("Play"));
    assert_eq!(b.x - a.x, 50.0 - 26.0);
    assert!(b.y > a.y, "taller than the height of controls: {b:?}");
    let (a, b) = sizes(&mut t, OptionButton::new(["One", "Two"]));
    assert_eq!(b.x - a.x, 50.0 - 26.0);
    let mut t = themed(Part::Field, wide);
    let (a, b) = sizes(&mut t, LineEdit::new(""));
    assert!(b.y > a.y);
    let (a, b) = sizes(&mut t, TextEdit::new(""));
    assert_eq!(b.y - a.y, 24.0);
}

#[test]
fn padding_of_a_panel_moves_its_children() {
    let mut t = themed(Part::Panel, |s| s.padding = Sides::new(1.0, 2.0, 3.0, 4.0));
    let root = t.ui.root();
    let panel = t.ui.add(root, PanelContainer::new().variation("own"));
    let child = t.ui.add(panel, Control);
    assert_eq!(t.rect(child), Rect::new(1.0, 2.0, 396.0, 294.0));
    t.ui[panel].set_padding(10.0);
    assert_eq!(t.rect(child), Rect::new(10.0, 10.0, 380.0, 280.0), "its own setting wins");
}

#[test]
fn text_moves_with_uneven_padding() {
    let at = |t: &mut Harness| {
        let list = t.ui.paint();
        let mut letters = list.items.iter().filter_map(|i| match i.shape {
            Shape::Text { pos, .. } => Some(pos),
            _ => None,
        });
        letters.next().unwrap()
    };
    let mut t = themed(Part::Button, |s| s.padding = Sides::new(33.0, 0.0, 13.0, 0.0));
    let root = t.ui.root();
    let b = t.ui.add(root, Button::new("Play"));
    let before = at(&mut t);
    t.ui.props_mut(b).variation = "own".into();
    assert_eq!(at(&mut t) - before, vec2(10.0, 0.0), "half the difference, as it is centred");
}

#[test]
fn one_node_can_have_its_own_box() {
    let mut t = Harness::new(100.0, 100.0);
    let root = t.ui.root();
    let style = StyleOverride {
        fill: Some(Color::WHITE),
        gradient: Some(Color::BLACK),
        radius: Some(Corners::new(1.0, 2.0, 3.0, 4.0)),
        border_width: Some(Sides::new(1.0, 2.0, 3.0, 4.0)),
        padding: Some(Sides::all(7.0)),
        shadow: Some(Shadow { color: Color::BLACK, offset: vec2(1.0, 2.0), blur: 3.0, spread: 4.0 }),
        ..StyleOverride::default()
    };
    let panel = t.ui.add(root, PanelContainer::new().style(style));
    let child = t.ui.add(panel, Control);
    assert_eq!(t.rect(child).pos(), vec2(7.0, 7.0));
    let list = t.ui.paint();
    let shadow = list.items.iter().find_map(|i| match i.shape {
        Shape::Shadow { rect, blur, .. } => Some((rect, blur)),
        _ => None,
    });
    assert_eq!(shadow, Some((Rect::new(-3.0, -2.0, 108.0, 108.0), 3.0)));
    let Shape::Box { radii, gradient, border_width, .. } = boxes(&mut t).pop().unwrap() else { unreachable!() };
    assert_eq!(radii, [1.0, 2.0, 3.0, 4.0]);
    assert_eq!((gradient, border_width), (Some(Color::BLACK), Sides::new(1.0, 2.0, 3.0, 4.0)));
}

#[test]
fn a_plain_fill_replaces_a_gradient() {
    let mut t = themed(Part::Panel, |s| s.gradient = Some(Color::BLACK));
    let root = t.ui.root();
    let style = StyleOverride { fill: Some(Color::WHITE), ..StyleOverride::default() };
    t.ui.add(root, PanelContainer::new().variation("own").style(style));
    let Shape::Box { gradient, .. } = boxes(&mut t).pop().unwrap() else { unreachable!() };
    assert_eq!(gradient, None);
}

#[test]
fn gradients_and_shadows_change_over_smoothly() {
    let mut t = Harness::new(100.0, 40.0);
    t.ui.set_motion(true);
    let theme = Theme::ledger().transition(Duration::from_millis(100)).variation("own", |_, p, st, s| {
        if p == Part::Button && st.hovered {
            (s.fill, s.gradient) = (Color::WHITE, Some(Color::BLACK));
            s.shadow = Some(Color::BLACK.into());
        }
    });
    t.ui.set_theme(theme);
    let root = t.ui.root();
    let b = t.ui.add(root, Button::new("").variation("own"));
    let lower = |t: &mut Harness| {
        boxes(t).iter().find_map(|s| match s {
            Shape::Box { rect, gradient, .. } if rect.w == 100.0 && rect.y == 0.0 => gradient.map(|g| g.r),
            _ => None,
        })
    };
    assert_eq!(lower(&mut t), None);
    t.hover(b);
    t.ui.paint();
    t.advance(Duration::from_millis(30));
    let half = lower(&mut t).unwrap();
    assert!((1..255).contains(&half), "{half}");
    t.advance(Duration::from_millis(200));
    assert_eq!(lower(&mut t), Some(0));
}
