//! Pixels. These need a driver with EGL device support and are skipped without one.
//!
//! Run with `PLEACH_SHOTS=some/folder` to also save a picture of every example.

#![cfg(not(target_os = "macos"))] // It has no EGL.
#![allow(clippy::duplicate_mod)] // The examples share their pictures.

use std::time::Duration;

use pleach::{prelude::*, render::Headless, testing::Harness};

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
    text_leaves_ink_where_it_should(&mut gpu);
    images_keep_their_colours(&mut gpu);
    clipping_is_exact(&mut gpu);
    scale_only_adds_detail(&mut gpu);
    many_glyph_sizes_survive_a_full_atlas(&mut gpu);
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

fn examples(gpu: &mut Headless) {
    /// Name, width, the example, and what to do with it first.
    type Shot = (&'static str, f32, fn(&mut Ui), fn(&mut Harness));
    let shots: [Shot; 14] = [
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
        ("gallery-petrol", 720.0, gallery::build, |t| t.ui.set_theme(Theme::petrol())),
        ("gallery-brick", 720.0, gallery::build, |t| t.ui.set_theme(Theme::brick())),
        ("gallery-pebble", 720.0, gallery::build, |t| {
            t.ui.set_theme(Theme::pebble());
            tab(t, 1);
        }),
        ("overlay", 720.0, overlay::build, |_| {}),
        ("glview", 800.0, glview::build, |_| {}),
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
