//! Materials: when they are drawn again, and how they follow styles. Pixels are in `render.rs`.

use std::time::Duration;

use pleach::{prelude::*, testing::Harness};

const STILL: &str = "uniform float k; vec4 paint(vec2 uv, vec4 base) { return base * k; }";
const MOVING: &str = "vec4 paint(vec2 uv, vec4 base) { return vec4(fract(time), 0.0, 0.0, 1.0); }";

fn with(m: &Material) -> StyleOverride {
    StyleOverride { material: Some(m.clone()), ..StyleOverride::default() }
}

fn panel(source: &str) -> (Harness, Handle<PanelContainer>) {
    let mut t = Harness::new(100.0, 100.0);
    t.ui.set_motion(true);
    let root = t.ui.root();
    let scroll = t.ui.add(root, ScrollContainer::new());
    let col = t.ui.add(scroll, VBoxContainer::new());
    let panel = PanelContainer::new().style(with(&Material::new(&Shader::new(source)))).min_size((0.0, 50.0));
    let panel = t.ui.add(col, panel);
    t.ui.add(col, Control.min_size((0.0, 500.0)));
    (t, panel)
}

fn moves(t: &mut Harness) -> bool {
    t.ui.paint();
    t.ui.needs_redraw()
}

#[test]
fn only_shaders_that_use_time_keep_drawing() {
    assert!(!moves(&mut panel(STILL).0));
    assert!(moves(&mut panel(MOVING).0));
    for quiet in ["// time\nfloat timeless;", "/* time */ float x_time;"] {
        assert!(!moves(&mut panel(&format!("{quiet}\n{STILL}")).0), "{quiet}");
    }
}

#[test]
fn they_rest_when_nobody_can_see_them() {
    let (mut t, p) = panel(MOVING);
    t.scroll(p, 200.0);
    assert!(!moves(&mut t), "scrolled out of sight");
    t.scroll(t.ui.root(), -200.0);
    assert!(moves(&mut t));
    t.ui.input(Input::Minimized(true));
    assert!(!t.ui.needs_redraw());
    t.ui.input(Input::Minimized(false));
    assert!(moves(&mut t));
    t.ui.set_motion(false);
    assert!(!moves(&mut t));
    t.ui.set_motion(true);
    t.ui.props_mut(p).visible = false;
    assert!(!moves(&mut t));
}

#[test]
fn time_stands_still_during_a_rest() {
    let (mut t, _) = panel(MOVING);
    assert_eq!(t.ui.paint().time, 0.0);
    t.advance(Duration::from_millis(500));
    let now = t.ui.paint().time;
    assert!((now - 0.5).abs() < 0.02, "{now}");
    t.ui.set_motion(false);
    t.ui.paint();
    t.advance(Duration::from_secs(60));
    assert_eq!(t.ui.paint().time, now);
    t.ui.set_motion(true);
    let on = t.ui.paint().time;
    assert!(on - now < 0.02, "goes on where it was: {on}");
}

#[test]
fn values_of_the_same_shader_change_over_smoothly() {
    let shader = Shader::new(STILL);
    let (rest, hover) = (Material::new(&shader).set("k", 0.0), Material::new(&shader).set("k", 1.0));
    let mut t = Harness::new(100.0, 40.0);
    t.ui.set_motion(true);
    let theme = Theme::ledger().transition(Duration::from_millis(100)).part(Part::Button, move |_, st, s| {
        s.material = Some(if st.hovered { hover.clone() } else { rest.clone() });
    });
    t.ui.set_theme(theme);
    let root = t.ui.root();
    let b = t.ui.add(root, Button::new(""));
    let k = |t: &mut Harness| {
        let list = t.ui.paint();
        let mut all = list.items.iter().filter_map(|i| match &i.shape {
            Shape::Box { material: Some(m), .. } => m.get("k"),
            _ => None,
        });
        match all.next() {
            Some(Uniform::Float(v)) => v,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(k(&mut t), 0.0);
    t.hover(b);
    t.ui.paint();
    t.advance(Duration::from_millis(30));
    let half = k(&mut t);
    assert!(half > 0.1 && half < 0.9, "{half}");
    t.advance(Duration::from_millis(200));
    assert_eq!(k(&mut t), 1.0);
}

#[test]
fn pictures_take_materials_too_and_keep_them() {
    let mut t = Harness::new(100.0, 100.0);
    let root = t.ui.root();
    let texture = |n| Texture::from_rgba(1, 1, vec![n; 4]);
    let m = Material::new(&Shader::new(STILL)).set("k", 0.5);
    let r = t.ui.add(root, TextureRect::new(texture(1)).material(m.clone()));
    t.ui[r].set_texture(texture(2));
    let list = t.ui.paint();
    let found = list.items.iter().find_map(|i| match &i.shape {
        Shape::Image { material, .. } => material.clone(),
        _ => None,
    });
    assert_eq!(found, Some(m));
}
