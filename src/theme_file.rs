//! Themes written as text. The README describes the format.

use std::{fmt, time::Duration};

use crate::{
    geom::{Color, Corners, Sides, vec2},
    theme::{ButtonStyle, ColorMode, Palette, Part, Shadow, State, Style, Theme},
};

/// A mistake in the text of a theme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeError {
    /// Counted from 1.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ThemeError {}

/// What went wrong, before anyone knows in which line.
type Parsed<T> = Result<T, String>;

type BaseFn = fn() -> Theme;
type StateFn = fn(&State) -> bool;
type ToneFn = fn(&Palette) -> Color;

const BASES: [(&str, BaseFn); 5] = [
    ("ledger", Theme::ledger),
    ("ember", Theme::ember),
    ("petrol", Theme::petrol),
    ("brick", Theme::brick),
    ("pebble", Theme::pebble),
];

const PARTS: [(&str, Part); 15] = [
    ("button", Part::Button),
    ("field", Part::Field),
    ("panel", Part::Panel),
    ("popup", Part::Popup),
    ("tooltip", Part::Tooltip),
    ("item", Part::Item),
    ("row", Part::Row),
    ("label", Part::Label),
    ("check", Part::Check),
    ("track", Part::Track),
    ("groove", Part::Groove),
    ("progress", Part::Progress),
    ("thumb", Part::Thumb),
    ("scroll_thumb", Part::ScrollThumb),
    ("tab", Part::Tab),
];

const TONES: [(&str, ToneFn); 9] = [
    ("panel", |p| p.panel),
    ("raised", |p| p.raised),
    ("field", |p| p.field),
    ("ink", |p| p.ink),
    ("muted", |p| p.muted),
    ("line", |p| p.line),
    ("edge", |p| p.edge),
    ("accent", |p| p.accent),
    ("on_accent", |p| p.on_accent),
];

const STATES: [(&str, StateFn); 5] = [
    ("hover", |s| s.hovered),
    ("pressed", |s| s.pressed),
    ("focused", |s| s.focused),
    ("disabled", |s| s.disabled),
    ("on", |s| s.on),
];

/// Finds `name`, or lists what there is.
fn pick<T: Copy>(what: &str, name: &str, from: &[(&str, T)]) -> Parsed<T> {
    from.iter().find(|(n, _)| *n == name).map(|(_, v)| *v).ok_or_else(|| {
        let names: Vec<_> = from.iter().map(|(n, _)| *n).collect();
        format!("there is no {what} `{name}`, only {}", names.join(", "))
    })
}

/// A colour that may depend on the palette, which changes with the mode and the accent.
#[derive(Clone, Debug)]
enum Tone {
    Fixed(Color),
    Named(ToneFn),
    Mix(Box<(Tone, Tone)>, f32),
    Fade(Box<Tone>, f32),
}

impl Tone {
    fn parse(text: &str) -> Parsed<Self> {
        if let Some((name, rest)) = text.split_once('(') {
            let inner = rest.strip_suffix(')').ok_or_else(|| format!("`{text}` is missing a )"))?;
            return match (name.trim(), &split(inner)?[..]) {
                ("mix", [a, b, t]) => Ok(Tone::Mix(Box::new((Tone::parse(a)?, Tone::parse(b)?)), fraction(t)?)),
                ("fade", [c, f]) => Ok(Tone::Fade(Box::new(Tone::parse(c)?), fraction(f)?)),
                ("mix", _) => Err("mix needs two colours and how much of the second: mix(raised, ink, 10%)".into()),
                ("fade", _) => Err("fade needs a colour and how much is left of it: fade(ink, 10%)".into()),
                (name, _) => Err(format!("there is no function `{name}`, only mix and fade")),
            };
        }
        match text {
            "white" => Ok(Tone::Fixed(Color::WHITE)),
            "black" => Ok(Tone::Fixed(Color::BLACK)),
            "transparent" => Ok(Tone::Fixed(Color::TRANSPARENT)),
            _ if text.starts_with('#') => fixed(text).map(Tone::Fixed),
            _ => pick("colour", text, &TONES).map(Tone::Named).map_err(|e| format!("{e}, or one like #e93939")),
        }
    }

    fn color(&self, p: &Palette) -> Color {
        match self {
            Tone::Fixed(c) => *c,
            Tone::Named(f) => f(p),
            Tone::Mix(of, t) => of.0.color(p).mix(of.1.color(p), *t),
            Tone::Fade(c, f) => c.color(p).fade(*f),
        }
    }
}

/// `#rrggbb` or `#rrggbbaa`.
fn fixed(text: &str) -> Parsed<Color> {
    let wrong = || format!("`{text}` is not a colour like #e93939");
    let digits = text.strip_prefix('#').filter(|d| matches!(d.len(), 6 | 8)).ok_or_else(wrong)?;
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(wrong());
    }
    let v = u32::from_str_radix(digits, 16).map_err(|_| wrong())?;
    let [r, g, b, a] = if digits.len() == 6 { v << 8 | 0xff } else { v }.to_be_bytes();
    Ok(Color::rgba(r, g, b, a))
}

/// Splits at spaces and commas, except inside brackets.
fn split(text: &str) -> Parsed<Vec<&str>> {
    let (mut out, mut depth, mut start) = (Vec::new(), 0, None);
    for (i, c) in text.char_indices() {
        let between = depth == 0 && (c == ',' || c.is_whitespace());
        match (between, start) {
            (true, Some(s)) => {
                out.push(&text[s..i]);
                start = None;
            }
            (false, None) => start = Some(i),
            _ => {}
        }
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return Err(format!("`{text}` has a ) too many")),
            ')' => depth -= 1,
            _ => {}
        }
    }
    if depth > 0 {
        return Err(format!("`{text}` is missing a )"));
    }
    out.extend(start.map(|s| &text[s..]));
    Ok(out)
}

fn number(text: &str) -> Parsed<f32> {
    text.parse().ok().filter(|v: &f32| v.is_finite()).ok_or_else(|| format!("`{text}` is not a number"))
}

/// A number that makes no sense below zero.
fn length(text: &str) -> Parsed<f32> {
    let v = number(text)?;
    if v < 0.0 { Err(format!("`{text}` must not be negative")) } else { Ok(v) }
}

/// `20%` or `0.2`.
fn fraction(text: &str) -> Parsed<f32> {
    match text.strip_suffix('%') {
        Some(v) => Ok(length(v)? / 100.0),
        None => length(text),
    }
}

fn one<'a>(values: &[&'a str]) -> Parsed<&'a str> {
    if let [v] = values { Ok(v) } else { Err("this needs exactly one value".into()) }
}

fn font_size(values: &[&str]) -> Parsed<f32> {
    let v = number(one(values)?)?;
    if (1.0..=500.0).contains(&v) { Ok(v) } else { Err("a font size goes from 1 to 500".into()) }
}

fn lengths(values: &[&str]) -> Parsed<Vec<f32>> {
    values.iter().map(|v| length(v)).collect()
}

/// In the order of style sheets: all, top and bottom then left and right, or clockwise from the top.
fn sides(values: &[&str]) -> Parsed<Sides> {
    match lengths(values)?[..] {
        [v] => Ok(Sides::all(v)),
        [y, x] => Ok(Sides::xy(x, y)),
        [top, right, bottom, left] => Ok(Sides::new(left, top, right, bottom)),
        _ => Err("this needs 1, 2 or 4 numbers".into()),
    }
}

fn corners(values: &[&str]) -> Parsed<Corners> {
    match lengths(values)?[..] {
        [v] => Ok(Corners::all(v)),
        [a, b, c, d] => Ok(Corners::new(a, b, c, d)),
        _ => Err("this needs 1 or 4 numbers".into()),
    }
}

type Change = Box<dyn Fn(&Palette, &mut Style)>;

/// One line inside a section.
fn change(key: &str, values: &[&str]) -> Parsed<Change> {
    let color = || Tone::parse(one(values)?);
    Ok(match key {
        "fill" => {
            let c = color()?;
            Box::new(move |p, s| (s.fill, s.gradient) = (c.color(p), None))
        }
        "gradient" => {
            let [top, bottom] = values else { return Err("a gradient needs two colours: top, bottom".into()) };
            let (top, bottom) = (Tone::parse(top)?, Tone::parse(bottom)?);
            Box::new(move |p, s| (s.fill, s.gradient) = (top.color(p), Some(bottom.color(p))))
        }
        "border" => {
            let c = color()?;
            Box::new(move |p, s| s.border = c.color(p))
        }
        "text" => {
            let c = color()?;
            Box::new(move |p, s| s.text = c.color(p))
        }
        "border_width" => {
            let v = sides(values)?;
            Box::new(move |_, s| s.border_width = v)
        }
        "padding" => {
            let v = sides(values)?;
            Box::new(move |_, s| s.padding = v)
        }
        "radius" => {
            let v = corners(values)?;
            Box::new(move |_, s| s.radius = v)
        }
        "lip" => {
            let v = length(one(values)?)?;
            Box::new(move |_, s| s.lip = v)
        }
        "font_size" => {
            let v = font_size(values)?;
            Box::new(move |_, s| s.font_size = v)
        }
        "bold" => {
            let v = pick("answer", one(values)?, &[("yes", true), ("no", false)])?;
            Box::new(move |_, s| s.bold = v)
        }
        "shadow" => {
            if values == ["none"] {
                return Ok(Box::new(|_, s| s.shadow = None));
            }
            let (c, x, y, blur, spread) = match values {
                [c, x, y, blur] => (c, x, y, blur, &"0"),
                [c, x, y, blur, spread] => (c, x, y, blur, spread),
                _ => return Err("a shadow needs a colour, x, y, blur and maybe spread, or none".into()),
            };
            let (c, offset) = (Tone::parse(c)?, vec2(number(x)?, number(y)?));
            let (blur, spread) = (length(blur)?, number(spread)?);
            Box::new(move |p, s| s.shadow = Some(Shadow { color: c.color(p), offset, blur, spread }))
        }
        _ => {
            return Err(format!(
                "there is no setting `{key}` for a part, only fill, gradient, border, border_width, radius, padding, \
                 lip, shadow, text, bold and font_size"
            ));
        }
    })
}

/// One line before the first section.
fn set(theme: Theme, key: &str, values: &[&str], whole: &str) -> Parsed<Theme> {
    let pixels = || length(one(values)?);
    let tones = || -> Parsed<[Color; 4]> {
        let all = values.iter().map(|v| fixed(v)).collect::<Parsed<Vec<_>>>()?;
        all.try_into().map_err(|_| "this needs 4 colours: panel, raised, field, ink".into())
    };
    Ok(match key {
        // Already dealt with.
        "base" => theme,
        "mode" => {
            let modes = [("system", ColorMode::System), ("light", ColorMode::Light), ("dark", ColorMode::Dark)];
            theme.mode(pick("mode", one(values)?, &modes)?)
        }
        "accent" => match values {
            [c] => theme.accent(fixed(c)?),
            [light, dark] => theme.accents(fixed(light)?, fixed(dark)?),
            _ => return Err("this needs one colour, or one for light and one for dark".into()),
        },
        "light" => theme.light_colors(tones()?),
        "dark" => theme.dark_colors(tones()?),
        "font" => {
            let size = theme.font_size;
            theme.font(whole, size)
        }
        "font_size" => {
            let family = theme.body().family;
            theme.font(&family, font_size(values)?)
        }
        "radius" => theme.corner_radius(pixels()?),
        "border" => theme.border(pixels()?),
        "control_height" => theme.control_height(pixels()?),
        "gap" => theme.gap(pixels()?),
        "buttons" => {
            let looks =
                [("outlined", ButtonStyle::Outlined), ("raised", ButtonStyle::Raised), ("filled", ButtonStyle::Filled)];
            theme.button_style(pick("button style", one(values)?, &looks)?)
        }
        "transition" => theme.transition(Duration::from_secs_f64(f64::from(pixels()?.min(60_000.0)) / 1000.0)),
        _ => {
            return Err(format!(
                "there is no setting `{key}` for the whole theme, only base, mode, accent, light, dark, font, \
                 font_size, radius, border, control_height, gap, buttons and transition"
            ));
        }
    })
}

/// What is between the brackets: a part, and optionally a variation and states.
struct Section {
    part: Part,
    variation: Option<String>,
    states: Vec<StateFn>,
    changes: Vec<Change>,
}

impl Section {
    fn parse(line: &str) -> Parsed<Self> {
        let name = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')).ok_or("a section ends with ]")?;
        let mut names = name.split(':').map(str::trim);
        let first = names.next().unwrap_or_default();
        let (part, variation) = first.split_once('.').map_or((first, None), |(p, v)| (p, Some(v)));
        Ok(Section {
            part: pick("part", part, &PARTS)?,
            variation: variation.map(String::from),
            states: names.map(|n| pick("state", n, &STATES)).collect::<Parsed<_>>()?,
            changes: Vec::new(),
        })
    }

    fn apply(&self, palette: &Palette, state: &State, s: &mut Style) {
        if self.states.iter().all(|is| is(state)) {
            self.changes.iter().for_each(|c| c(palette, s));
        }
    }
}

fn setting(line: &str) -> Parsed<(&str, &str)> {
    let (key, value) = line.split_once('=').ok_or("expected a line like `radius = 4`")?;
    Ok((key.trim(), value.trim()))
}

pub(crate) fn parse(text: &str) -> Result<Theme, ThemeError> {
    let lines = || {
        let lines = text.lines().enumerate().map(|(i, l)| (i + 1, l.trim()));
        lines.filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
    };
    let at = |line: usize| move |message: String| ThemeError { line, message };
    let mut theme = Theme::default();
    // Everything else changes the base, wherever that is named.
    for (n, line) in lines().take_while(|(_, l)| !l.starts_with('[')) {
        if let Ok(("base", name)) = setting(line) {
            theme = pick("theme", name, &BASES).map_err(at(n))?();
        }
    }
    let mut sections: Vec<Section> = Vec::new();
    for (n, line) in lines() {
        if line.starts_with('[') {
            sections.push(Section::parse(line).map_err(at(n))?);
            continue;
        }
        let (key, value) = setting(line).map_err(at(n))?;
        let values = split(value).map_err(at(n))?;
        match sections.last_mut() {
            Some(s) => s.changes.push(change(key, &values).map_err(at(n))?),
            None => theme = set(theme, key, &values, value).map_err(at(n))?,
        }
    }
    let (named, parts): (Vec<_>, Vec<_>) = sections.into_iter().partition(|s| s.variation.is_some());
    for s in parts {
        theme = theme.part(s.part, move |t, state, style| s.apply(&t.palette, &state, style));
    }
    for s in named {
        let name = s.variation.clone().unwrap_or_default();
        theme = theme.variation(&name, move |t, part, state, style| {
            if part == s.part {
                s.apply(&t.palette, &state, style);
            }
        });
    }
    Ok(theme)
}
