//! Pictures that are loaded while the interface goes on.

use std::{
    io::Cursor,
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

use image::{ImageFormat, Rgba, RgbaImage};
use pleach::{prelude::*, testing::Harness};

fn encoded(w: u32, h: u32, format: ImageFormat) -> Vec<u8> {
    let picture = image::DynamicImage::from(RgbaImage::from_pixel(w, h, Rgba([200, 40, 30, 255])));
    let mut out = Cursor::new(Vec::new());
    // JPEG has no transparency.
    picture.to_rgb8().write_to(&mut out, format).unwrap();
    out.into_inner()
}

fn png(w: u32, h: u32) -> Vec<u8> {
    encoded(w, h, ImageFormat::Png)
}

/// The size in memory and the opacity of every picture in the next frame.
fn shown(t: &mut Harness) -> Vec<(Vec2, f32)> {
    let list = t.ui.paint();
    let pictures = list.items.iter().filter_map(|i| match &i.shape {
        Shape::Image { texture, alpha, .. } => Some((texture.size(), *alpha)),
        _ => None,
    });
    pictures.collect()
}

/// An interface with an event loop, and what tells that loop to wake up.
fn live() -> (Harness, Handle<VBoxContainer>, Receiver<()>) {
    let mut t = Harness::new(400.0, 400.0);
    let (tx, rx) = channel();
    t.ui.on_wake(move || {
        tx.send(()).ok();
    });
    let root = t.ui.root();
    let col = t.ui.add(root, VBoxContainer::new());
    (t, col, rx)
}

fn wait(t: &mut Harness, rx: &Receiver<()>) {
    rx.recv_timeout(Duration::from_secs(20)).expect("no picture came");
    t.advance(Duration::from_millis(10));
}

type Log = Arc<Mutex<Vec<String>>>;

/// A picture that writes down when it is read.
fn logged(name: &str, log: &Log) -> ImageSource {
    let (name, log) = (name.to_owned(), log.clone());
    ImageSource::read(name.clone(), move || {
        log.lock().unwrap().push(name.clone());
        Ok(png(8, 8))
    })
}

/// A picture that is not there until the sender says so, or is dropped.
fn slow(name: &str, log: &Log) -> (ImageSource, Sender<()>) {
    let (tx, rx) = channel();
    let (rx, name, log) = (Mutex::new(rx), name.to_owned(), log.clone());
    let source = ImageSource::read(name.clone(), move || {
        log.lock().unwrap().push(name.clone());
        rx.lock().unwrap().recv().ok();
        Ok(png(8, 8))
    });
    (source, tx)
}

fn rect(source: ImageSource) -> impl IntoNode<Handle = Handle<TextureRect>> {
    TextureRect::from_source(source).min_size((20.0, 20.0))
}

#[test]
fn png_jpeg_and_webp_can_be_shown() {
    for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
        let mut t = Harness::new(100.0, 100.0);
        t.ui.insert_state(Vec::<Vec2>::new());
        let root = t.ui.root();
        let r = t.ui.add(root, TextureRect::from_source(ImageSource::bytes("a", encoded(40, 30, format))));
        t.ui.connect(r, TextureRect::LOADED, |ui, size| ui.state_mut::<Vec<Vec2>>().push(size));
        assert_eq!(shown(&mut t), [(vec2(40.0, 30.0), 1.0)], "{format:?}");
        shown(&mut t);
        assert_eq!(*t.ui.state::<Vec<Vec2>>(), [vec2(40.0, 30.0)], "told once");
    }
}

#[test]
fn pictures_come_from_files_too() {
    let path = std::env::temp_dir().join(format!("pleach-test-{}.jpg", std::process::id()));
    std::fs::write(&path, encoded(16, 16, ImageFormat::Jpeg)).unwrap();
    let mut t = Harness::new(100.0, 100.0);
    let root = t.ui.root();
    t.ui.add(root, TextureRect::from_source(ImageSource::file(&path)));
    let seen = shown(&mut t);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(seen, [(vec2(16.0, 16.0), 1.0)]);
}

#[test]
fn large_pictures_are_shrunk_to_about_the_size_they_are_shown_at() {
    let mut t = Harness::new(100.0, 100.0);
    let root = t.ui.root();
    let source = ImageSource::bytes("large", png(1600, 800));
    let r = t.ui.add(root, TextureRect::from_source(source).min_size((50.0, 50.0)).h(Align::Start).v(Align::Start));
    t.ui.insert_state(Vec2::ZERO);
    t.ui.connect(r, TextureRect::LOADED, |ui, size| *ui.state_mut() = size);
    let small = shown(&mut t)[0].0;
    assert!(small.y >= 50.0 && small.y <= 100.0 && small.x == small.y * 2.0, "{small:?}");
    assert_eq!(*t.ui.state::<Vec2>(), vec2(1600.0, 800.0), "the signal gives the real size");
    // Enlarging it loads a better one, up to what there is.
    t.ui.props_mut(r).min_size = vec2(100.0, 100.0);
    t.ui.resize(vec2(100.0, 100.0), 2.0);
    let large = shown(&mut t)[0].0;
    assert!(large.y >= 200.0 && large.y < 400.0, "{large:?}");
}

#[test]
fn the_interface_does_not_wait_for_a_picture() {
    let (mut t, col, rx) = live();
    t.ui.set_motion(true);
    let (source, ready) = slow("a", &Log::default());
    let r = t.ui.add(col, rect(source.clone()));
    assert!(shown(&mut t).is_empty());
    let place = t.rect(r);
    let held = t.ui.paint().items.iter().any(|i| matches!(i.shape, Shape::Box { rect, .. } if rect == place));
    assert!(held, "something marks its place");
    t.advance(Duration::from_secs(1));
    assert!(!t.ui.needs_redraw(), "waiting costs nothing");
    ready.send(()).unwrap();
    wait(&mut t, &rx);
    assert!(shown(&mut t)[0].1 < 1.0, "it fades in");
    t.advance(Duration::from_secs(1));
    assert_eq!(shown(&mut t)[0].1, 1.0);
    // The same picture somewhere else is there at once.
    t.ui.add(col, rect(source));
    let alphas: Vec<_> = shown(&mut t).into_iter().map(|s| s.1).collect();
    assert_eq!(alphas, [1.0, 1.0]);
}

#[test]
fn what_is_on_screen_now_comes_first_and_the_rest_is_skipped() {
    let (mut t, col, rx) = live();
    let log = Log::default();
    let (first, ready) = slow("first", &log);
    t.ui.add(col, rect(first));
    t.ui.paint();
    while log.lock().unwrap().is_empty() {
        std::thread::yield_now();
    }
    let gone = t.ui.add(col, rect(logged("gone", &log)));
    let hidden = t.ui.add(col, rect(logged("hidden", &log)));
    t.ui.add(col, rect(logged("old", &log)));
    t.ui.paint();
    t.ui.remove(gone);
    t.ui.hide(hidden);
    for name in ["new 1", "new 2"] {
        t.ui.add(col, rect(logged(name, &log)));
    }
    t.ui.paint();
    ready.send(()).unwrap();
    while shown(&mut t).len() < 4 {
        wait(&mut t, &rx);
    }
    assert_eq!(*log.lock().unwrap(), ["first", "new 1", "new 2", "old"]);
    t.ui.show(hidden);
    while shown(&mut t).len() < 5 {
        wait(&mut t, &rx);
    }
}

#[test]
fn a_picture_that_cannot_be_loaded_says_why_and_can_be_tried_again() {
    let mut t = Harness::new(100.0, 100.0);
    t.ui.insert_state(Vec::<String>::new());
    let root = t.ui.root();
    let data: Arc<Mutex<Vec<u8>>> = Arc::default();
    let reads = Log::default();
    let (d, log) = (data.clone(), reads.clone());
    let source = ImageSource::read("cover", move || {
        log.lock().unwrap().push("read".into());
        let d = d.lock().unwrap().clone();
        if d.is_empty() { Err("still downloading".into()) } else { Ok(d) }
    });
    let r = t.ui.add(root, TextureRect::from_source(source.clone()));
    t.ui.connect(r, TextureRect::LOAD_FAILED, |ui, why| ui.state_mut::<Vec<String>>().push(why));
    (0..3).for_each(|_| assert!(shown(&mut t).is_empty()));
    assert_eq!(reads.lock().unwrap().len(), 1, "it is not tried over and over");
    *data.lock().unwrap() = b"this is no picture".to_vec();
    t.ui.forget_image(&source);
    assert!(shown(&mut t).is_empty());
    *data.lock().unwrap() = png(8, 8);
    t.ui.forget_image(&source);
    assert_eq!(shown(&mut t).len(), 1);
    let why = t.ui.state::<Vec<String>>();
    assert!(why.len() == 2 && why[0] == "still downloading" && !why[1].is_empty(), "{why:?}");
}

#[test]
fn reading_code_that_panics_only_costs_its_own_picture() {
    let (mut t, col, rx) = live();
    t.ui.add(col, rect(ImageSource::read("bad", || panic!("on purpose"))));
    t.ui.paint();
    wait(&mut t, &rx);
    t.ui.add(col, rect(logged("good", &Log::default())));
    t.ui.paint();
    wait(&mut t, &rx);
    assert_eq!(shown(&mut t).len(), 1);
}

#[test]
fn a_changed_picture_replaces_the_old_one_once_it_is_forgotten() {
    let (mut t, col, rx) = live();
    let side = Arc::new(Mutex::new(8));
    let s = side.clone();
    let source = ImageSource::read("a", move || Ok(png(*s.lock().unwrap(), 8)));
    t.ui.add(col, rect(source.clone()));
    t.ui.paint();
    wait(&mut t, &rx);
    *side.lock().unwrap() = 10;
    t.ui.forget_image(&source);
    assert_eq!(shown(&mut t), [(vec2(8.0, 8.0), 1.0)], "the old one stays until then");
    wait(&mut t, &rx);
    assert_eq!(shown(&mut t), [(vec2(10.0, 8.0), 1.0)]);
}

#[test]
fn memory_for_pictures_is_limited() {
    let mut t = Harness::new(100.0, 100.0);
    let root = t.ui.root();
    let log = Log::default();
    // Room for two of them, at 4 bytes for each of 64 pixels.
    t.ui.set_image_memory(600);
    let show = |t: &mut Harness, name: &str| {
        let r = t.ui.add(root, rect(logged(name, &log)));
        (0..3).for_each(|_| assert_eq!(shown(t).len(), 1));
        t.ui.remove(r);
        std::mem::take(&mut *log.lock().unwrap()).len()
    };
    assert_eq!(["a", "b", "a", "c", "a", "b"].map(|n| show(&mut t, n)), [1, 1, 0, 1, 0, 1]);
    t.ui.set_image_memory(0);
    assert_eq!(["a", "a"].map(|n| show(&mut t, n)), [1, 1]);
}

#[test]
fn changing_the_source_changes_the_picture() {
    let (mut t, col, rx) = live();
    let log = Log::default();
    let r = t.ui.add(col, rect(logged("a", &log)));
    t.ui.paint();
    wait(&mut t, &rx);
    t.ui[r].set_source(logged("a", &log));
    assert_eq!(shown(&mut t).len(), 1, "the same one again changes nothing");
    let (b, ready) = slow("b", &log);
    t.ui[r].set_source(b);
    assert!(shown(&mut t).is_empty(), "never the wrong picture");
    while !log.lock().unwrap().contains(&"b".into()) {
        std::thread::yield_now();
    }
    // An answer for an earlier source is not shown either.
    t.ui[r].set_source(logged("c", &log));
    t.ui.paint();
    ready.send(()).unwrap();
    while shown(&mut t).is_empty() {
        wait(&mut t, &rx);
    }
    t.ui[r].set_source(None);
    assert!(shown(&mut t).is_empty());
    t.ui[r].set_texture(Texture::from_rgba(1, 1, vec![9; 4]));
    assert_eq!(shown(&mut t), [(vec2(1.0, 1.0), 1.0)]);
}

#[test]
fn a_texture_can_be_loaded_without_a_node() {
    let (mut t, _, rx) = live();
    t.ui.insert_state(Vec::<String>::new());
    let tell = |ui: &mut Ui, r: std::result::Result<Texture, String>| {
        let line = r.map_or_else(|_| "failed".into(), |t| format!("{} x {}", t.size().x, t.size().y));
        ui.state_mut::<Vec<String>>().push(line);
    };
    let source = ImageSource::bytes("a", png(1000, 500));
    t.ui.load_texture(&source, 100.0, tell);
    t.ui.paint();
    wait(&mut t, &rx);
    t.ui.load_texture(&ImageSource::file("/there/is/no/such.png"), 100.0, tell);
    wait(&mut t, &rx);
    t.ui.load_texture(&source, 5000.0, tell);
    wait(&mut t, &rx);
    assert_eq!(*t.ui.state::<Vec<String>>(), ["100 x 50", "failed", "1000 x 500"]);
}

#[test]
fn a_list_of_covers_loads_only_those_in_sight() {
    let (mut t, col, rx) = live();
    let log = Log::default();
    let l = log.clone();
    let list = VirtualList::new(40.0, move |_, i| TextureRect::from_source(logged(&i.to_string(), &l)));
    let list = t.ui.add(col, list.count(10_000).v_expand(true));
    while shown(&mut t).len() < 10 {
        wait(&mut t, &rx);
    }
    assert_eq!(log.lock().unwrap().len(), 10);
    t.ui[list].refresh();
    assert_eq!(shown(&mut t).len(), 10, "no flicker");
}
