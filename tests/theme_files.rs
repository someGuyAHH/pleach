//! Themes written as text, and files that are read again when they change.

use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

use pleach::{prelude::*, testing::Harness};

const REST: State = State { hovered: false, pressed: false, focused: false, disabled: false, on: false };
const HOVER: State = State { hovered: true, ..REST };

fn parse(text: &str) -> Theme {
    Theme::parse(text).unwrap_or_else(|e| panic!("{e}"))
}

fn error(text: &str) -> (usize, String) {
    let e = Theme::parse(text).expect_err("this has a mistake");
    (e.line, e.message)
}

#[test]
fn the_top_sets_what_the_whole_theme_shares() {
    let t = parse(
        "# A comment
        base = petrol
        mode = dark
        accent = #ff2e2e
        font = Noto Sans
        font_size = 15
        radius = 4
        border = 1.5
        control_height = 30
        gap = 6
        buttons = filled
        transition = 80",
    );
    assert_eq!((t.font_size, t.radius, t.border, t.control_height, t.gap), (15.0, 4.0, 1.5, 30.0, 6.0));
    assert_eq!((t.buttons, t.transition), (ButtonStyle::Filled, Duration::from_millis(80)));
    assert_eq!(&*t.body().family, "Noto Sans");
    let same = Theme::petrol().mode(ColorMode::Dark).accent(Color::hex(0xff2e2e));
    assert_eq!(t.palette, same.palette);
    assert_eq!(parse("").palette, Theme::default().palette);
}

#[test]
fn light_and_dark_can_differ() {
    let text = "light = #ffffff, #eeeeee, #dddddd, #000000
        dark = #000000 #111111 #222222 #ffffff
        accent = #a00000, #ff8080";
    let of = |mode: &str| parse(&format!("{text}\nmode = {mode}")).palette;
    assert_eq!((of("light").panel, of("light").accent), (Color::WHITE, Color::hex(0xa00000)));
    assert_eq!((of("dark").panel, of("dark").accent), (Color::BLACK, Color::hex(0xff8080)));
}

#[test]
fn sections_style_parts_and_states() {
    let t = parse(
        "base = petrol
        [button]
        gradient = raised, mix(raised, ink, 50%)
        padding = 6 14
        radius = 1 2 3 4
        border_width = 1 2 3 4
        shadow = fade(black, 20%) 1 -2 6 3
        bold = yes
        lip = 2
        font_size = 18

        [button:hover]
        fill = accent
        border = transparent
        text = #12345680
        shadow = none",
    );
    let p = t.palette;
    let s = t.style(Part::Button, "", REST);
    assert_eq!((s.fill, s.gradient), (p.raised, Some(p.raised.mix(p.ink, 0.5))));
    assert_eq!(s.padding, Sides::xy(14.0, 6.0));
    assert_eq!(s.radius, Corners::new(1.0, 2.0, 3.0, 4.0));
    assert_eq!(s.border_width, Sides::new(4.0, 1.0, 2.0, 3.0), "from the top, clockwise");
    let shadow = Shadow { color: Color::BLACK.fade(0.2), offset: vec2(1.0, -2.0), blur: 6.0, spread: 3.0 };
    assert_eq!((s.shadow, s.bold, s.lip, s.font_size), (Some(shadow), true, 2.0, 18.0));
    let s = t.style(Part::Button, "", HOVER);
    assert_eq!((s.fill, s.gradient, s.border), (p.accent, None, Color::TRANSPARENT));
    assert_eq!((s.text, s.shadow, s.font_size), (Color::rgba(0x12, 0x34, 0x56, 0x80), None, 18.0));
    assert_eq!(t.style(Part::Panel, "", REST), Theme::petrol().style(Part::Panel, "", REST));
}

#[test]
fn states_can_be_combined_and_variations_named() {
    let t = parse(
        "[row:on:hover]
        fill = white
        [button.danger]
        text = accent
        [button.danger:hover]
        text = black
        [label.danger]
        bold = yes",
    );
    let on = State { on: true, ..REST };
    assert_ne!(t.style(Part::Row, "", on).fill, Color::WHITE);
    assert_eq!(t.style(Part::Row, "", State { hovered: true, ..on }).fill, Color::WHITE);
    let text = |variation, state| t.style(Part::Button, variation, state).text;
    assert_eq!((text("danger", REST), text("danger", HOVER)), (t.palette.accent, Color::BLACK));
    assert_eq!(text("", REST), t.palette.ink);
    assert!(t.style(Part::Label, "danger", REST).bold);
}

#[test]
fn colours_follow_the_accent_and_mode_of_the_moment() {
    let t = parse("[panel]\nfill = accent").mode(ColorMode::Dark).accent(Color::hex(0x77ccff));
    assert_eq!(t.style(Part::Panel, "", REST).fill, t.palette.accent);
    assert_eq!(t.palette.accent, Color::hex(0x77ccff));
}

#[test]
fn mistakes_come_with_their_line() {
    for (text, line, hint) in [
        ("radius = 4\nradios = 5", 2, "radios"),
        ("radius", 1, "="),
        ("radius = round", 1, "number"),
        ("radius = -2", 1, "negative"),
        ("font_size = 0", 1, "1 to 500"),
        ("gap = NaN", 1, "number"),
        ("base = petrrol", 1, "ledger"),
        ("accent = red", 1, "red"),
        ("accent = ink", 1, "#"),
        ("accent = #12345", 1, "#12345"),
        ("\n[buton]\nfill = ink", 2, "button"),
        ("[button:hovered]", 1, "hover"),
        ("[button", 1, "]"),
        ("[button]\nfill = mix(ink, accent)", 2, "mix"),
        ("[button]\nfill = fade(ink, 20%", 2, ")"),
        ("[button]\nfill = ink ink", 2, "one"),
        ("[button]\npadding = 1 2 3", 2, "1, 2 or 4"),
        ("[button]\nbold = maybe", 2, "yes"),
        ("[button]\nbase = petrol", 2, "base"),
        ("[button]\nshadow = black", 2, "shadow"),
        ("light = #ffffff", 1, "4"),
        ("[button]\nfill = fade(é, 2%)", 2, "é"),
    ] {
        let (at, message) = error(text);
        assert_eq!(at, line, "{text:?}: {message}");
        assert!(message.contains(hint), "{text:?}: {message}");
    }
    assert_eq!(Theme::parse("a = 1").unwrap_err().to_string().split(':').next(), Some("line 1"));
}

fn file(name: &str, text: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::write(&path, text).unwrap();
    path
}

/// Lets time pass until something is true, for at most five seconds.
fn until(t: &mut Harness, f: impl Fn(&Harness) -> bool) -> bool {
    let start = Instant::now();
    while !f(t) {
        if start.elapsed() > Duration::from_secs(5) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
        t.ui.tick(Instant::now());
    }
    true
}

#[test]
fn a_watched_file_is_read_again_when_it_is_saved() {
    let path = file("watched.theme", "radius = 3");
    let mut t = Harness::new(100.0, 100.0);
    t.ui.insert_state(Vec::<String>::new());
    t.ui.watch_file(&path, |ui, text| match text.and_then(|t| Ok(Theme::parse(&t)?)) {
        Ok(theme) => ui.set_theme(theme),
        Err(e) => ui.state_mut::<Vec<String>>().push(e.to_string()),
    });
    assert_eq!(t.ui.theme().radius, 3.0, "at once");
    fs::write(&path, "radius = 12").unwrap();
    assert!(until(&mut t, |t| t.ui.theme().radius == 12.0));
    // The last good one stays.
    fs::write(&path, "radius = twelve").unwrap();
    assert!(until(&mut t, |t| !t.ui.state::<Vec<String>>().is_empty()));
    assert_eq!(t.ui.theme().radius, 12.0);
    fs::remove_file(&path).unwrap();
    assert!(until(&mut t, |t| t.ui.state::<Vec<String>>().len() == 2));
    fs::write(&path, "radius = 5").unwrap();
    assert!(until(&mut t, |t| t.ui.theme().radius == 5.0));
}

#[test]
fn a_file_that_does_not_exist_can_still_be_watched() {
    let path = file("later.theme", "");
    fs::remove_file(&path).unwrap();
    let mut t = Harness::new(100.0, 100.0);
    t.ui.insert_state(Vec::<bool>::new());
    t.ui.watch_file(&path, |ui, text| ui.state_mut::<Vec<bool>>().push(text.is_ok()));
    assert_eq!(*t.ui.state::<Vec<bool>>(), [false]);
    fs::write(&path, "here").unwrap();
    assert!(until(&mut t, |t| *t.ui.state::<Vec<bool>>() == [false, true]));
}
