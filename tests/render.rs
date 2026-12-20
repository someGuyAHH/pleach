//! Pixels. These need a driver with EGL device support and are skipped without one.
//!
//! Run with `PLEACH_SHOTS=some/folder` to also save a picture of every example.

#![cfg(not(target_os = "macos"))] // It has no EGL.
#![allow(clippy::duplicate_mod)] // The examples share their pictures.

use std::time::Duration;

use pleach::{prelude::*, render::Headless, testing::Harness};

#[path = "../examples/animation.rs"]
mod animation;
#[path = "../examples/gallery.rs"]
mod gallery;
#[path = "../examples/glview.rs"]
mod glview;
#[path = "../examples/hello.rs"]
mod hello;
#[path = "../examples/importer.rs"]
mod importer;
#[path = "../examples/overlay.rs"]
mod overlay;
#[path = "../examples/preview/main.rs"]
mod preview;

type Image = image::RgbaImage;

fn pixel(img: &Image, x: u32, y: u32) -> Color {
    let p = img.get_pixel(x, y).0;
    Color::rgba(p[0], p[1], p[2], p[3])
}

fn close(a: Color, b: Color) -> bool {
    let d = |a: u8, b: u8| a.abs_diff(b) <= 2;
    d(a.r, b.r) && d(a.g, b.g) && d(a.b, b.b)
}

/// One test, because every context needs its own thread and they are slow to make.
#[test]
fn rendering() {
    let mut gpu = match Headless::new() {
        Ok(g) => g,
        Err(e) => return eprintln!("skipped, no offscreen OpenGL: {e}"),
    };
    eprintln!("rendering with {}", gpu.driver());
    boxes_are_exact(&mut gpu);
    styled_boxes_are_exact(&mut gpu);
    shadows_go_where_they_are_told(&mut gpu);
    shaders_paint_boxes(&mut gpu);
    shaders_paint_pictures(&mut gpu);
    a_broken_shader_leaves_the_normal_look(&mut gpu);
    text_leaves_ink_where_it_should(&mut gpu);
    images_keep_their_colours(&mut gpu);
    clipping_is_exact(&mut gpu);
    scale_only_adds_detail(&mut gpu);
    many_glyph_sizes_survive_a_full_atlas(&mut gpu);
    looks_move_fade_and_scale(&mut gpu);
    looks_nest_and_clip(&mut gpu);
    a_scaled_letter_keeps_its_shape(&mut gpu);
    a_dialog_dims_only_what_is_behind(&mut gpu);
    icons_fill_their_outline(&mut gpu);
    a_slider_shows_its_second_range(&mut gpu);
    pictures_have_round_corners(&mut gpu);
    shrunk_pictures_stay_smooth(&mut gpu);
    a_list_shows_its_selection_and_the_drop_line(&mut gpu);
    a_row_lights_up_under_what_is_dragged(&mut gpu);
    examples(&mut gpu);
}

struct Paint(fn(&mut Painter));

impl Widget for Paint {
    fn draw(&mut self, _: &mut Cx, p: &mut Painter) {
        (self.0)(p);
    }
}

fn shot(gpu: &mut Headless, w: f32, h: f32, f: fn(&mut Painter)) -> Image {
    let mut t = Harness::new(w, h);
    let root = t.ui.root();
    t.ui.add(root, Paint(f));
    gpu.capture(&mut t.ui).unwrap()
}

const RED: Color = Color::hex(0xff0000);
const BLUE: Color = Color::hex(0x0000ff);
const PANEL: Color = Color::hex(0xf4f4f4);

fn boxes_are_exact(gpu: &mut Headless) {
    let img = shot(gpu, 60.0, 40.0, |p| {
        p.rounded(Rect::new(10.0, 10.0, 20.0, 20.0), [0.0; 4], RED, BLUE, 2.0);
        p.rounded(Rect::new(35.0, 10.0, 20.0, 20.0), [10.0, 0.0, 10.0, 0.0], RED, BLUE, 0.0);
    });
    for (x, y, c) in [
        (9, 15, PANEL),
        (10, 15, BLUE),
        (11, 15, BLUE),
        (12, 15, RED),
        (27, 15, RED),
        (28, 15, BLUE),
        (30, 15, PANEL),
        (10, 10, BLUE),
        (29, 29, BLUE),
    ] {
        assert_eq!(pixel(&img, x, y), c, "at {x}, {y}");
    }
    // Round corners at the top left and bottom right, square ones at the others.
    for (x, y, c) in [(35, 10, PANEL), (54, 10, RED), (54, 29, PANEL), (35, 29, RED), (45, 20, RED)] {
        assert_eq!(pixel(&img, x, y), c, "at {x}, {y}");
    }
}

fn plain() -> Style {
    Style { fill: RED, border: BLUE, ..Style::default() }
}

fn styled_boxes_are_exact(gpu: &mut Headless) {
    let img = shot(gpu, 160.0, 60.0, |p| {
        // Only a line on the left and a thicker one below.
        let sides = Style { border_width: Sides::new(3.0, 0.0, 0.0, 5.0), ..plain() };
        p.style(Rect::new(10.0, 10.0, 40.0, 40.0), &sides);
        // From white at the top to black at the bottom.
        let shade = Style { fill: Color::WHITE, gradient: Some(Color::BLACK), ..Style::default() };
        p.style(Rect::new(60.0, 10.0, 40.0, 40.0), &shade);
        // The round corners away from the line have none of its colour.
        let round = Style { radius: 12.0.into(), border_width: Sides::new(4.0, 0.0, 0.0, 0.0), ..plain() };
        p.style(Rect::new(110.0, 10.0, 40.0, 40.0), &round);
    });
    for (x, y, c) in [
        (9, 30, PANEL),
        (10, 30, BLUE),
        (12, 30, BLUE),
        (13, 30, RED),
        (49, 30, RED),
        (30, 10, RED),
        (30, 44, RED),
        (30, 45, BLUE),
        (30, 49, BLUE),
        (30, 50, PANEL),
        (110, 30, BLUE),
        (113, 30, BLUE),
        (114, 30, RED),
        (149, 30, RED),
    ] {
        assert_eq!(pixel(&img, x, y), c, "at {x}, {y}");
    }
    let grey = [10, 20, 30, 49].map(|y| pixel(&img, 80, y).r);
    assert!(grey[0] > 248 && grey[3] < 7, "{grey:?}");
    assert!(grey[1].abs_diff(188) < 3 && grey[2].abs_diff(124) < 3, "{grey:?}");
    for (x, y) in (135..150).flat_map(|x| (10..50).map(move |y| (x, y))) {
        let c = pixel(&img, x, y);
        assert!(c.b <= PANEL.b && c.b <= c.g.saturating_add(2), "a trace of blue at {x}, {y}: {c:?}");
    }
}

fn shadows_go_where_they_are_told(gpu: &mut Headless) {
    let img = shot(gpu, 100.0, 100.0, |p| {
        let shadow = Shadow { color: Color::BLACK, offset: vec2(20.0, 0.0), blur: 2.0, spread: 5.0 };
        p.style(Rect::new(30.0, 30.0, 40.0, 40.0), &Style { shadow: Some(shadow), ..plain() });
    });
    let dark = |x, y| pixel(&img, x, y).r < 40;
    assert!(dark(80, 50) && dark(91, 50) && dark(80, 28), "moved to the right and larger than the box");
    assert_eq!([pixel(&img, 20, 50), pixel(&img, 50, 15)], [PANEL; 2]);
}

fn material(source: &str) -> Material {
    Material::new(&Shader::new(source))
}

/// A window of 40 by 40 with one box in it, 5 pixels from every side.
fn painted(gpu: &mut Headless, s: Style) -> Image {
    let mut t = Harness::new(40.0, 40.0);
    let root = t.ui.root();
    t.ui.add(root, Painted(s));
    let img = gpu.capture(&mut t.ui).unwrap();
    assert_eq!(pixel(&img, 2, 2), PANEL, "nothing outside of it");
    img
}

struct Painted(Style);

impl Widget for Painted {
    fn draw(&mut self, _: &mut Cx, p: &mut Painter) {
        p.style(Rect::new(5.0, 5.0, 30.0, 30.0), &self.0);
    }
}

fn shaders_paint_boxes(gpu: &mut Headless) {
    // Where it is, how large the box is, and the colour the theme has there.
    let m = material("vec4 paint(vec2 uv, vec4 base) { return vec4(uv, size.x / 60.0, 1.0); }");
    let img = painted(gpu, Style { border_width: 2.0.into(), material: Some(m), radius: 8.0.into(), ..plain() });
    assert_eq!((pixel(&img, 5, 5), pixel(&img, 5, 20)), (PANEL, BLUE), "corners and border stay");
    assert!(close(pixel(&img, 20, 20), Color::rgb(132, 132, 128)), "{:?}", pixel(&img, 20, 20));
    assert!(close(pixel(&img, 30, 10), Color::rgb(217, 47, 128)), "{:?}", pixel(&img, 30, 10));
    let m = material("vec4 paint(vec2 uv, vec4 base) { return vec4(base.bgr, base.a * 0.5); }");
    let img = painted(gpu, Style { fill: RED, material: Some(m), ..Style::default() });
    assert!(close(pixel(&img, 20, 20), PANEL.mix(BLUE, 0.5)), "half of it shows through");

    // Values of every kind, with a shader that two boxes share.
    let shader = Shader::new(
        "uniform float a; uniform vec2 b; uniform vec4 c; uniform vec3 d; uniform int n;
        vec4 paint(vec2 uv, vec4 base) { return vec4(a + float(n) * 0.2, b.y, c.b * d.r, c.a); }",
    );
    let m = Material::new(&shader).set("a", 0.2).set("b", vec2(0.0, 0.4)).set("c", BLUE).set("d", RED).set("n", 2.0);
    let img = painted(gpu, Style { material: Some(m.clone()), ..Style::default() });
    assert!(close(pixel(&img, 20, 20), Color::rgb(153, 102, 255)), "{:?}", pixel(&img, 20, 20));
    let m = m.set("a", 0.0).set("nothing", 1.0);
    let img = painted(gpu, Style { material: Some(m), ..Style::default() });
    assert!(close(pixel(&img, 20, 20), Color::rgb(102, 102, 255)), "{:?}", pixel(&img, 20, 20));

    // A node that fades, and normal things drawn before and after.
    let mut t = Harness::new(60.0, 20.0);
    let root = t.ui.root();
    let row = t.ui.add(root, HBoxContainer::new().gap(0.0));
    let m = material("vec4 paint(vec2 uv, vec4 base) { return vec4(0.0, 0.0, 1.0, 1.0); }");
    let style = StyleOverride { material: Some(m), border_width: Some(0.0.into()), ..StyleOverride::default() };
    t.ui.add(row, ColorRect::new(RED).h_expand(true));
    let mid = t.ui.add(row, PanelContainer::new().style(style).h_expand(true));
    t.ui.add(row, ColorRect::new(RED).h_expand(true));
    t.ui.set_look(mid, Look { opacity: 0.5, ..Look::default() });
    let img = gpu.capture(&mut t.ui).unwrap();
    assert_eq!((pixel(&img, 10, 10), pixel(&img, 50, 10)), (RED, RED));
    assert!(close(pixel(&img, 30, 10), PANEL.mix(BLUE, 0.5)), "{:?}", pixel(&img, 30, 10));
}

fn shaders_paint_pictures(gpu: &mut Headless) {
    let mut t = Harness::new(40.0, 40.0);
    let root = t.ui.root();
    let texture = Texture::from_rgba(1, 1, vec![200, 100, 0, 255]);
    let m = material("vec4 paint(vec2 uv, vec4 base) { return uv.y < 0.5 ? base : vec4(vec3(base.g), base.a); }");
    t.ui.add(root, TextureRect::new(texture).fit(ImageFit::Stretch).radius(10.0).material(m));
    let img = gpu.capture(&mut t.ui).unwrap();
    assert_eq!(pixel(&img, 0, 0), PANEL);
    assert_eq!(pixel(&img, 20, 10), Color::rgb(200, 100, 0));
    assert_eq!(pixel(&img, 20, 30), Color::rgb(100, 100, 100));
}

fn a_broken_shader_leaves_the_normal_look(gpu: &mut Headless) {
    let good = "vec4 paint(vec2 uv, vec4 base) { return vec4(0.0, 0.0, 1.0, 1.0); }";
    let bad = "vec4 paint(vec2 uv, vec4 base) {\n    return nonsense;\n}";
    let mut t = Harness::new(40.0, 40.0);
    t.ui.insert_state(Vec::<String>::new());
    t.ui.on_shader_error(|ui, _, message| {
        let message = message.to_owned();
        ui.state_mut::<Vec<String>>().push(message);
    });
    let shader = Shader::new(bad);
    let root = t.ui.root();
    t.ui.add(root, Painted(Style { fill: RED, material: Some(Material::new(&shader)), ..Style::default() }));
    let mut look = |t: &mut Harness| {
        let img = gpu.capture(&mut t.ui).unwrap();
        (pixel(&img, 20, 20), t.ui.state::<Vec<String>>().len())
    };
    assert_eq!(look(&mut t), (RED, 1));
    assert_eq!(look(&mut t), (RED, 1), "told once");
    let message = t.ui.state::<Vec<String>>()[0].clone();
    assert!(message.contains("nonsense") && message.contains('2'), "{message}");
    t.ui.set_shader(&shader, good);
    assert!(t.ui.needs_redraw());
    assert_eq!(look(&mut t), (BLUE, 1));
    t.ui.set_shader(&shader, bad);
    assert_eq!(look(&mut t), (BLUE, 2), "the last one that worked stays");
}

fn text_leaves_ink_where_it_should(gpu: &mut Headless) {
    let mut t = Harness::new(200.0, 60.0);
    let root = t.ui.root();
    let l = t.ui.add(root, Label::new("Hamburg").h(Align::Start).v(Align::Start));
    let r = t.rect(l);
    let img = gpu.capture(&mut t.ui).unwrap();
    let dark = |x0: u32, x1: u32, y0: u32, y1: u32| {
        (x0..x1).flat_map(|x| (y0..y1).map(move |y| (x, y))).filter(|(x, y)| pixel(&img, *x, *y).r < 90).count()
    };
    assert!(dark(0, r.w as u32, 0, r.h as u32) > 150);
    assert_eq!(dark(r.w as u32 + 2, 200, 0, 60), 0);
    assert_eq!(dark(0, 200, r.h as u32, 60), 0);
}

fn images_keep_their_colours(gpu: &mut Headless) {
    let mut t = Harness::new(40.0, 20.0);
    let root = t.ui.root();
    let pixels = [RED, BLUE].iter().flat_map(|c| [c.r, c.g, c.b, 255]).collect();
    let rect = TextureRect::new(Texture::from_rgba(2, 1, pixels).pixelated()).fit(ImageFit::Stretch);
    t.ui.add(root, rect);
    let img = gpu.capture(&mut t.ui).unwrap();
    assert_eq!(
        (pixel(&img, 5, 5), pixel(&img, 19, 10), pixel(&img, 20, 10), pixel(&img, 39, 19)),
        (RED, RED, BLUE, BLUE)
    );
}

fn clipping_is_exact(gpu: &mut Headless) {
    let img = shot(gpu, 40.0, 40.0, |p| {
        p.clipped(Rect::new(10.0, 10.0, 10.0, 10.0), |p| {
            p.clipped(Rect::new(15.0, 0.0, 40.0, 40.0), |p| p.fill(Rect::new(0.0, 0.0, 40.0, 40.0), RED));
        });
    });
    for (x, y, c) in [(14, 12, PANEL), (15, 10, RED), (19, 19, RED), (20, 12, PANEL), (16, 9, PANEL), (16, 20, PANEL)] {
        assert_eq!(pixel(&img, x, y), c, "at {x}, {y}");
    }
}

fn scale_only_adds_detail(gpu: &mut Headless) {
    let mut t = Harness::new(120.0, 60.0);
    let root = t.ui.root();
    t.ui.add(root, Button::new("Ok").variation("primary"));
    let one = gpu.capture(&mut t.ui).unwrap();
    t.ui.resize(vec2(120.0, 60.0), 2.0);
    let two = gpu.capture(&mut t.ui).unwrap();
    assert_eq!(two.dimensions(), (240, 120));
    assert!(close(pixel(&one, 10, 10), pixel(&two, 20, 20)));
}

/// Large text in many sizes needs more than the first atlas can hold.
fn many_glyph_sizes_survive_a_full_atlas(gpu: &mut Headless) {
    let mut t = Harness::new(900.0, 700.0);
    let root = t.ui.root();
    let col = t.ui.add(root, VBoxContainer::new().gap(0.0));
    for i in 0..12 {
        let style = StyleOverride { font_size: Some(70.0 + i as f32 * 2.0), ..StyleOverride::default() };
        t.ui.add(col, Label::new("ABCDEFGHIJKLMN").style(style).min_size(vec2(0.0, 50.0)));
    }
    t.ui.resize(vec2(900.0, 1400.0), 1.0);
    let img = gpu.capture(&mut t.ui).unwrap();
    for i in 0..12 {
        let (w, h) = img.dimensions();
        let band = (h / 13 * i)..(h / 13 * (i + 1));
        let ink = band.flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| pixel(&img, *x, *y).r < 60).count();
        assert!(ink > 500, "row {i} is missing");
    }
}

/// A red square of 20 by 20 pixels with its corner at 20, 20.
fn square(t: &mut Harness) -> (Handle<MarginContainer>, Handle<ColorRect>) {
    let root = t.ui.root();
    let area = t.ui.add(root, MarginContainer::new(20.0));
    (area, t.ui.add(area, ColorRect::new(RED).min_size((20.0, 20.0)).h(Align::Start).v(Align::Start)))
}

fn looks_move_fade_and_scale(gpu: &mut Headless) {
    let mut t = Harness::new(100.0, 100.0);
    let (_, node) = square(&mut t);
    let mut check = |look: Look, points: &[(u32, u32, Color)]| {
        t.ui.set_look(node, look);
        let img = gpu.capture(&mut t.ui).unwrap();
        for (x, y, c) in points {
            assert!(close(pixel(&img, *x, *y), *c), "{look:?} at {x}, {y}: {:?}", pixel(&img, *x, *y));
        }
    };
    let plain = Look::default();
    check(plain, &[(19, 30, PANEL), (20, 20, RED), (39, 39, RED), (40, 30, PANEL)]);
    // Fractions of a pixel are rounded, so the edges stay sharp.
    let moved = Look { offset: vec2(30.4, 10.0), ..plain };
    check(moved, &[(20, 20, PANEL), (49, 35, PANEL), (50, 30, RED), (69, 49, RED), (70, 35, PANEL)]);
    check(Look { opacity: 0.5, ..plain }, &[(30, 30, PANEL.mix(RED, 0.5)), (19, 30, PANEL)]);
    check(Look { opacity: 0.0, ..plain }, &[(30, 30, PANEL)]);
    check(Look { scale: 2.0, ..plain }, &[(9, 30, PANEL), (10, 10, RED), (49, 49, RED), (50, 30, PANEL)]);
    check(Look { scale: 0.5, ..plain }, &[(24, 30, PANEL), (25, 25, RED), (34, 34, RED), (35, 30, PANEL)]);
    check(Look { scale: 0.0, ..plain }, &[(30, 30, PANEL)]);
}

fn looks_nest_and_clip(gpu: &mut Headless) {
    let mut t = Harness::new(100.0, 100.0);
    let root = t.ui.root();
    let area = t.ui.add(root, Control);
    let scroll = t.ui.add(area, ScrollContainer::new().min_size((40.0, 40.0)));
    let node = t.ui.add(scroll, ColorRect::new(RED).min_size((20.0, 20.0)).h(Align::Start));
    // The clip of a container moves and grows along with it.
    t.ui.set_look(scroll, Look { offset: vec2(50.0, 0.0), ..Look::default() });
    t.ui.set_look(node, Look { offset: vec2(30.0, 0.0), opacity: 0.5, ..Look::default() });
    let img = gpu.capture(&mut t.ui).unwrap();
    let half = PANEL.mix(RED, 0.5);
    for (x, c) in [(79, PANEL), (80, half), (89, half), (90, PANEL)] {
        assert!(close(pixel(&img, x, 10), c), "at {x}: {:?}", pixel(&img, x, 10));
    }
    // A disabled node fades once, on top of its look.
    t.ui.set_look(scroll, Look::default());
    t.ui.set_look(node, Look { opacity: 0.5, ..Look::default() });
    t.ui.props_mut(area).disabled = true;
    t.ui.props_mut(node).disabled = true;
    let img = gpu.capture(&mut t.ui).unwrap();
    assert!(close(pixel(&img, 10, 10), PANEL.mix(RED, 0.225)), "{:?}", pixel(&img, 10, 10));
}

fn a_scaled_letter_keeps_its_shape(gpu: &mut Headless) {
    let mut t = Harness::new(200.0, 100.0);
    let root = t.ui.root();
    let label = t.ui.add(root, Label::new("Hamburg").h(Align::Center).v(Align::Center));
    let bounds = |img: &Image| {
        let ink: Vec<_> = img.enumerate_pixels().filter(|(.., p)| p.0[0] < 120).map(|(x, y, _)| (x, y)).collect();
        let (x, y) = (ink.iter().map(|p| p.0), ink.iter().map(|p| p.1));
        let (w, h) = (x.clone().max().unwrap() - x.min().unwrap(), y.clone().max().unwrap() - y.min().unwrap());
        (w as f32, h as f32, ink.len() as f32)
    };
    let one = bounds(&gpu.capture(&mut t.ui).unwrap());
    t.ui.set_look(label, Look { scale: 2.0, ..Look::default() });
    let two = bounds(&gpu.capture(&mut t.ui).unwrap());
    assert!((two.0 / one.0 - 2.0).abs() < 0.1 && (two.1 / one.1 - 2.0).abs() < 0.17, "{one:?} {two:?}");
    assert!((two.2 / one.2 - 4.0).abs() < 1.0, "{one:?} {two:?}");
}

fn pictures_have_round_corners(gpu: &mut Headless) {
    let mut t = Harness::new(40.0, 40.0);
    let root = t.ui.root();
    let red = Texture::from_rgba(1, 1, vec![RED.r, RED.g, RED.b, 255]);
    let r = t.ui.add(root, TextureRect::new(red).radius(12.0));
    let img = gpu.capture(&mut t.ui).unwrap();
    for (x, y) in [(0, 0), (39, 0), (0, 39), (39, 39), (2, 2)] {
        assert_eq!(pixel(&img, x, y), PANEL, "at {x}, {y}");
    }
    for (x, y) in [(20, 0), (0, 20), (39, 20), (20, 39), (5, 5), (20, 20)] {
        assert_eq!(pixel(&img, x, y), RED, "at {x}, {y}");
    }
    t.ui[r].set_radius(0.0);
    assert_eq!(pixel(&gpu.capture(&mut t.ui).unwrap(), 0, 0), RED);
}

fn shrunk_pictures_stay_smooth(gpu: &mut Headless) {
    // Black and white pixels in turn are an even grey from far away.
    let board = (0..240 * 240).flat_map(|i| [if (i / 240 + i % 240) % 2 == 0 { 0 } else { 255 }, 0, 0, 255]);
    let board = Texture::from_rgba(240, 240, board.collect());
    for side in [100.0, 37.0, 13.0] {
        let mut t = Harness::new(side, side);
        let root = t.ui.root();
        t.ui.add(root, TextureRect::new(board.clone()));
        let img = gpu.capture(&mut t.ui).unwrap();
        for p in img.pixels() {
            assert!(p.0[0].abs_diff(128) < 12, "{} at {side} pixels", p.0[0]);
        }
    }
}

fn a_list_shows_its_selection_and_the_drop_line(gpu: &mut Headless) {
    let mut t = Harness::new(120.0, 100.0);
    let accent = t.ui.theme().palette.accent;
    let root = t.ui.root();
    let list = t.ui.add(root, VirtualList::new(20.0, |_, _| Control).count(100).reorderable(true));
    t.ui[list].set_selected([1]);
    let img = gpu.capture(&mut t.ui).unwrap();
    assert_eq!((pixel(&img, 50, 10), pixel(&img, 50, 50)), (PANEL, PANEL));
    assert!(close(pixel(&img, 1, 30), accent));
    let tint = pixel(&img, 50, 30);
    assert!(tint != PANEL && !close(tint, accent), "text stays readable on it: {tint:?}");
    // The bar on the right is there because not all rows fit.
    assert_eq!(pixel(&img, 107, 30), PANEL);
    assert_ne!(pixel(&img, 113, 10), PANEL);
    t.move_to(vec2(50.0, 30.0));
    t.press();
    t.move_to(vec2(50.0, 58.0));
    let img = gpu.capture(&mut t.ui).unwrap();
    assert_eq!([59, 60].map(|y| pixel(&img, 50, y)), [accent; 2]);
    assert_eq!([57, 62].map(|y| pixel(&img, 50, y)), [PANEL; 2]);
}

fn a_row_lights_up_under_what_is_dragged(gpu: &mut Headless) {
    let mut t = Harness::new(120.0, 100.0);
    let accent = t.ui.theme().palette.accent;
    let root = t.ui.root();
    let col = t.ui.add(root, VBoxContainer::new().gap(0.0));
    let card = t.ui.add(col, Control.min_size((0.0, 20.0)));
    t.ui.add(col, VirtualList::new(20.0, |_, _| Control).count(3).accepts_onto(|_, _| true).v_expand(true));
    t.ui.set_draggable(card, "", 1);
    t.move_to(vec2(50.0, 10.0));
    t.press();
    t.move_to(vec2(50.0, 50.0));
    let img = gpu.capture(&mut t.ui).unwrap();
    assert!(close(pixel(&img, 50, 40), accent) && close(pixel(&img, 50, 59), accent));
    let inside = pixel(&img, 50, 50);
    assert!(inside != PANEL && !close(inside, accent), "text stays readable on it: {inside:?}");
    assert_eq!([30, 70].map(|y| pixel(&img, 50, y)), [PANEL; 2]);
}

fn a_slider_shows_its_second_range(gpu: &mut Headless) {
    let mut t = Harness::new(214.0, 40.0);
    let root = t.ui.root();
    let slider = t.ui.add(root, HSlider::new(0.0, 100.0, 20.0));
    let mut row = |t: &mut Harness| {
        let img = gpu.capture(&mut t.ui).unwrap();
        [10.0, 40.0, 60.0, 90.0].map(|v| pixel(&img, (7.0 + 2.0 * v) as u32, 20))
    };
    let [done, rest, ..] = row(&mut t);
    assert_ne!(done, rest);
    // It may start before the value and reach past the end.
    for (range, shown) in [((10.0, 50.0), [false, true, false, false]), ((50.0, 900.0), [false, false, true, true])] {
        t.ui[slider].set_secondary(Some(range));
        let seen = row(&mut t);
        assert_eq!(seen[0], done, "the value stays on top");
        for (i, yes) in shown.into_iter().enumerate().skip(1) {
            assert_eq!(seen[i] != rest, yes, "{range:?} at {i}");
        }
    }
    t.ui[slider].set_secondary(None);
    assert_eq!(row(&mut t), [done, rest, rest, rest]);
}

fn icons_fill_their_outline(gpu: &mut Headless) {
    // The left half of the box, with a hole that runs the other way around.
    const HALF: Icon = Icon::path("M0 0h5v10h-5z M1 1v3h3v-3z", 10.0);
    for (scale, look) in [(1.0, 1.0), (2.0, 1.0), (1.0, 2.0)] {
        let mut t = Harness::new(40.0, 40.0);
        t.ui.resize(vec2(40.0, 40.0), scale);
        let root = t.ui.root();
        let icon = t.ui.add(root, IconRect::new(HALF).h(Align::Center).v(Align::Center));
        t.ui.props_mut(icon).style.text = Some(RED);
        // Icons are a quarter larger than the text.
        t.ui.props_mut(icon).style.font_size = Some(8.0);
        t.ui.set_look(icon, Look { scale: look, ..Look::default() });
        let img = gpu.capture(&mut t.ui).unwrap();
        let k = scale * look;
        let at = |x: f32, y: f32| {
            let middle = 20.0 * scale;
            pixel(&img, (middle + (x - 5.0) * k) as u32, (middle + (y - 5.0) * k) as u32)
        };
        for (x, y, c) in [(2.5, 7.5, RED), (2.5, 2.5, PANEL), (7.5, 5.0, PANEL), (-1.0, 5.0, PANEL)] {
            assert!(close(at(x, y), c), "{:?} at {x}, {y}, times {scale} and {look}", at(x, y));
        }
        // Stretching makes the outermost pixels soft.
        assert!(look != 1.0 || at(0.5, 9.5) == RED);
    }
}

fn a_dialog_dims_only_what_is_behind(gpu: &mut Headless) {
    let mut t = Harness::new(60.0, 40.0);
    let root = t.ui.root();
    t.ui.add(root, ColorRect::new(Color::WHITE));
    let dialog = t.ui.open_dialog(ColorRect::new(RED).min_size((20.0, 10.0)));
    let img = gpu.capture(&mut t.ui).unwrap();
    assert_eq!(pixel(&img, 30, 20), RED);
    let behind = pixel(&img, 5, 5);
    assert!((100..180).contains(&behind.r) && behind.r == behind.b, "{behind:?}");
    t.ui.close_dialog(dialog);
    assert_eq!(pixel(&gpu.capture(&mut t.ui).unwrap(), 5, 5), Color::WHITE);
}

fn examples(gpu: &mut Headless) {
    /// Name, width, the example, and what to do with it first.
    type Shot = (&'static str, f32, fn(&mut Ui), fn(&mut Harness));
    let shots: [Shot; 19] = [
        ("hello", 400.0, hello::build, |_| {}),
        ("importer", 720.0, importer::build, |_| {}),
        ("importer-dark", 720.0, importer::build, |t| t.ui.set_system_dark(true)),
        ("importer-menu", 720.0, importer::build, |t| {
            let root = t.ui.root();
            let mode: Handle<OptionButton> = t.ui.get(root, "Mode");
            t.click(mode);
            t.key(Key::Down);
        }),
        ("importer-running", 720.0, importer::build, |t| {
            let root = t.ui.root();
            let (list, go): (Handle<ItemList>, Handle<Button>) = (t.ui.get(root, "Files"), t.ui.get(root, "Import"));
            t.click(list);
            t.key(Key::End);
            t.click(go);
            t.advance(Duration::from_millis(1200));
            let alpha: Handle<CheckBox> = t.ui.get(root, "Alpha");
            t.hover(alpha);
            t.advance(Duration::from_millis(700));
        }),
        ("gallery-buttons", 720.0, gallery::build, |t| (0..5).for_each(|_| t.key(Key::Tab))),
        ("gallery-values", 720.0, gallery::build, |t| tab(t, 1)),
        ("gallery-text", 720.0, gallery::build, |t| {
            tab(t, 2);
            let root = t.ui.root();
            let notes: Handle<TextEdit> = t.ui.get(root, "Notes");
            t.click(notes);
            t.type_text("\nThird line, ğüşiöç, 日本語, 🙂");
            t.key_with(Key::Home, Mods::SHIFT);
        }),
        ("gallery-lists", 720.0, gallery::build, |t| tab(t, 3)),
        ("gallery-ember", 720.0, gallery::build, |t| t.ui.set_theme(Theme::ember().mode(ColorMode::Light))),
        ("gallery-ember-dark", 720.0, gallery::build, |t| t.ui.set_theme(Theme::ember().mode(ColorMode::Dark))),
        ("gallery-ember-values", 720.0, gallery::build, |t| {
            t.ui.set_theme(Theme::ember().mode(ColorMode::Dark));
            tab(t, 1);
        }),
        ("gallery-ember-lists", 720.0, gallery::build, |t| {
            t.ui.set_theme(Theme::ember().mode(ColorMode::Dark));
            tab(t, 3);
        }),
        ("gallery-petrol", 720.0, gallery::build, |t| t.ui.set_theme(Theme::petrol())),
        ("gallery-brick", 720.0, gallery::build, |t| t.ui.set_theme(Theme::brick())),
        ("gallery-pebble", 720.0, gallery::build, |t| {
            t.ui.set_theme(Theme::pebble());
            tab(t, 1);
        }),
        ("overlay", 720.0, overlay::build, |_| {}),
        ("glview", 800.0, glview::build, |_| {}),
        ("animation", 720.0, animation::build, |t| {
            t.ui.set_motion(true);
            t.key(Key::PlayPause);
            t.advance(Duration::from_millis(150));
            t.key_with(Key::Char('f'), Mods::CTRL);
            t.type_text("b");
            t.key(Key::Down);
        }),
    ];
    let folder = std::env::var_os("PLEACH_SHOTS").map(std::path::PathBuf::from);
    for (name, w, build, act) in shots {
        let mut t = Harness::new(w, if name == "hello" { 200.0 } else { 480.0 });
        build(&mut t.ui);
        act(&mut t);
        let img = gpu.capture(&mut t.ui).unwrap();
        let colours: std::collections::HashSet<_> = img.pixels().map(|p| p.0).collect();
        assert!(colours.len() > 20, "{name} looks empty");
        if let Some(f) = &folder {
            img.save(f.join(format!("{name}.png"))).unwrap();
        }
    }
    if let Some(f) = &folder {
        let mut t = Harness::new(980.0, 700.0);
        preview::build(&mut t.ui);
        for page in &preview::PAGES {
            preview::open(&mut t.ui, page.name);
            gpu.capture(&mut t.ui).unwrap().save(f.join(format!("page-{}.png", page.name))).unwrap();
        }
        let page = preview::open(&mut t.ui, "PopupMenu");
        let more: Handle<Button> = t.ui.get(page, "More");
        t.click(more);
        t.key(Key::Up);
        t.key(Key::Enter);
        gpu.capture(&mut t.ui).unwrap().save(f.join("used-dialog.png")).unwrap();
        t.key(Key::Escape);
        let page = preview::open(&mut t.ui, "Label");
        let align: Handle<OptionButton> = t.ui.get(page, "Align");
        t.click(align);
        t.key(Key::Down);
        t.key(Key::Enter);
        gpu.capture(&mut t.ui).unwrap().save(f.join("used-label.png")).unwrap();
        let page = preview::open(&mut t.ui, "VSlider");
        let band: Handle<VSlider> = t.ui.get(page, "60 Hz");
        let r = t.rect(band);
        t.drag(r.center(), vec2(r.center().x, r.y + 30.0));
        let preset: Handle<OptionButton> = t.ui.get(page, "Preset");
        t.click(preset);
        (0..2).for_each(|_| t.key(Key::Down));
        t.key(Key::Enter);
        t.ui.set_system_dark(true);
        gpu.capture(&mut t.ui).unwrap().save(f.join("used-vslider.png")).unwrap();
        for (name, zoom) in [("zoom-in", 1.5), ("zoom-out", 0.67)] {
            t.ui.set_zoom(zoom);
            let img = gpu.capture(&mut t.ui).unwrap();
            assert_eq!(img.dimensions(), (980, 700));
            img.save(f.join(format!("{name}.png"))).unwrap();
        }
    }
}

fn tab(t: &mut Harness, i: usize) {
    let root = t.ui.root();
    let tabs: Handle<TabContainer> = t.ui.get(root, "Tabs");
    t.ui[tabs].set_current(i);
}
