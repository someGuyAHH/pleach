//! Colours, sizes and the styles built from them.

use std::{collections::HashMap, fmt, rc::Rc, time::Duration};

use crate::{
    geom::{Color, Corners, Sides, Vec2, vec2},
    shader::Material,
    text::{DEFAULT_FONT, Font},
    theme_file::{self, ThemeError},
};

/// Whether to use the light or the dark palette.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorMode {
    /// Match the desktop.
    #[default]
    System,
    Light,
    Dark,
}

/// The shape of ordinary buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonStyle {
    #[default]
    Outlined,
    /// Outlined, with a darker bottom edge.
    Raised,
    /// A tinted block without an outline.
    Filled,
}

/// The colours a theme resolves to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Window background.
    pub panel: Color,
    /// Buttons and panels that sit above the background.
    pub raised: Color,
    /// Text fields and lists.
    pub field: Color,
    pub ink: Color,
    pub muted: Color,
    /// Quiet separators.
    pub line: Color,
    /// Outlines of controls.
    pub edge: Color,
    pub accent: Color,
    /// Text on top of the accent colour.
    pub on_accent: Color,
}

impl Palette {
    fn is_dark(&self) -> bool {
        self.panel.luminance() < self.ink.luminance()
    }

    /// Derives every colour from four base tones and an accent, moving the accent
    /// until it stands out from the background.
    fn derive([panel, raised, field, ink]: [Color; 4], accent: Color, dark: bool) -> Self {
        let (target, away) = if dark { (4.5, Color::WHITE) } else { (3.2, Color::BLACK) };
        let mut accent = accent;
        for _ in 0..14 {
            if accent.contrast(panel) >= target {
                break;
            }
            accent = accent.mix(away, 0.12);
        }
        let white = accent.contrast(Color::WHITE);
        let on_accent =
            if white >= 4.5 || white >= accent.contrast(Color::BLACK) { Color::WHITE } else { Color::BLACK };
        Palette {
            panel,
            raised,
            field,
            ink,
            accent,
            on_accent,
            muted: ink.mix(panel, 0.3),
            line: panel.mix(ink, 0.16),
            edge: panel.mix(ink, 0.5),
        }
    }
}

/// What a style is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Button,
    /// Text fields, lists and other sunken surfaces.
    Field,
    Panel,
    Popup,
    Tooltip,
    /// A row in an [`ItemList`](crate::ItemList) or a menu.
    Item,
    /// What a [`VirtualList`](crate::VirtualList) draws behind a row.
    Row,
    Label,
    /// The box of a check box or the body of a switch.
    Check,
    /// The empty part of a progress bar.
    Track,
    /// The empty part of a slider.
    Groove,
    /// The filled part of a slider or progress bar.
    Progress,
    /// Slider handles.
    Thumb,
    ScrollThumb,
    /// The title of a tab. The border is the line below it.
    Tab,
}

/// What the user is doing to a widget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
    pub disabled: bool,
    /// Selected, checked or current.
    pub on: bool,
}

/// What a box casts on the things behind it. A colour alone makes the shadow of popups.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shadow {
    pub color: Color,
    /// How far it is moved from the box.
    pub offset: Vec2,
    /// How soft its edge is.
    pub blur: f32,
    /// How much larger than the box it is, on every side.
    pub spread: f32,
}

impl From<Color> for Shadow {
    fn from(color: Color) -> Self {
        Shadow { color, offset: vec2(0.0, 5.0), blur: 18.0, spread: 0.0 }
    }
}

/// How to draw one part in one state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub fill: Color,
    /// Lets `fill` change into this colour from top to bottom.
    pub gradient: Option<Color>,
    pub border: Color,
    pub border_width: Sides,
    pub radius: Corners,
    /// Space between the border and what is inside, for buttons, fields, panels, popups, tooltips
    /// and rows. It is the same in every state: that of the resting state counts. The line and the
    /// handle of a slider have nothing inside, and get smaller by it instead.
    pub padding: Sides,
    /// Height of the darker strip along the bottom edge.
    pub lip: f32,
    pub shadow: Option<Shadow>,
    /// A shader that makes something else of `fill` and `gradient`.
    pub material: Option<Material>,
    pub text: Color,
    pub bold: bool,
    pub font_size: f32,
}

/// Per-node changes applied on top of the theme. Unset fields keep the theme's value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StyleOverride {
    /// Also takes away the gradient, if the theme has one here.
    pub fill: Option<Color>,
    pub gradient: Option<Color>,
    pub border: Option<Color>,
    pub border_width: Option<Sides>,
    pub radius: Option<Corners>,
    pub padding: Option<Sides>,
    pub shadow: Option<Shadow>,
    pub material: Option<Material>,
    pub text: Option<Color>,
    pub bold: Option<bool>,
    pub font_size: Option<f32>,
}

impl StyleOverride {
    pub(crate) fn apply(&self, s: &mut Style) {
        if let Some(fill) = self.fill {
            (s.fill, s.gradient) = (fill, None);
        }
        s.gradient = self.gradient.or(s.gradient);
        s.border = self.border.unwrap_or(s.border);
        s.border_width = self.border_width.unwrap_or(s.border_width);
        s.radius = self.radius.unwrap_or(s.radius);
        s.padding = self.padding.unwrap_or(s.padding);
        s.shadow = self.shadow.or(s.shadow);
        if self.material.is_some() {
            s.material = self.material.clone();
        }
        s.text = self.text.unwrap_or(s.text);
        s.bold = self.bold.unwrap_or(s.bold);
        s.font_size = self.font_size.unwrap_or(s.font_size);
    }
}

type PartFn = Rc<dyn Fn(&Theme, State, &mut Style)>;
type VariationFn = Rc<dyn Fn(&Theme, Part, State, &mut Style)>;

/// The look of an application. Start from a preset and change what you need:
///
/// ```
/// use pleach::prelude::*;
///
/// let theme = Theme::ledger()
///     .accent(Color::hex(0x2f4fc0))
///     .corner_radius(4.0)
///     .variation("danger", |theme, part, state, style| {
///         if part == Part::Button && !state.pressed {
///             style.text = theme.palette.accent;
///         }
///     });
/// ```
#[derive(Clone)]
pub struct Theme {
    light: [Color; 4],
    dark: [Color; 4],
    mode: ColorMode,
    /// For light and dark.
    accents: [Color; 2],
    family: Rc<str>,
    pub font_size: f32,
    pub radius: f32,
    pub border: f32,
    /// Height of buttons, fields and list rows.
    pub control_height: f32,
    /// Space between children of a container.
    pub gap: f32,
    pub buttons: ButtonStyle,
    /// How long hovering, pressing and switching take to show.
    pub transition: Duration,
    /// The colours in use. Resolved when the theme is installed.
    pub palette: Palette,
    parts: Vec<(Part, PartFn)>,
    variations: HashMap<String, Vec<VariationFn>>,
}

impl fmt::Debug for Theme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Theme").field("accents", &self.accents).field("mode", &self.mode).finish_non_exhaustive()
    }
}

impl Default for Theme {
    fn default() -> Self {
        Theme::ledger()
    }
}

const fn tones(v: [u32; 4]) -> [Color; 4] {
    [Color::hex(v[0]), Color::hex(v[1]), Color::hex(v[2]), Color::hex(v[3])]
}

impl Theme {
    fn preset(light: [u32; 4], dark: [u32; 4], accent: u32) -> Self {
        let (light, dark, accent) = (tones(light), tones(dark), Color::hex(accent));
        Theme {
            light,
            dark,
            mode: ColorMode::System,
            accents: [accent; 2],
            family: DEFAULT_FONT.into(),
            font_size: 16.0,
            radius: 0.0,
            border: 2.0,
            control_height: 32.0,
            gap: 8.0,
            buttons: ButtonStyle::Outlined,
            transition: Duration::from_millis(120),
            palette: Palette::derive(light, accent, false),
            parts: Vec::new(),
            variations: HashMap::new(),
        }
    }

    /// Black on near-white with square corners, heavy outlines and a red accent. The default.
    pub fn ledger() -> Self {
        Self::preset([0xf4f4f4, 0xffffff, 0xffffff, 0x000000], [0x1c1c1c, 0x2a2a2a, 0x101010, 0xffffff], 0xe93939)
    }

    /// Cool grey-green with a petrol accent.
    pub fn petrol() -> Self {
        Self::preset([0xe4e9e7, 0xf5f8f7, 0xffffff, 0x15201f], [0x20292a, 0x2e393a, 0x151b1c, 0xe6eeec], 0x0d6672)
            .corner_radius(5.0)
            .border(1.0)
    }

    /// Warm grey with raised buttons and a brick accent.
    pub fn brick() -> Self {
        Self::preset([0xebe5e2, 0xfaf7f6, 0xffffff, 0x271d1a], [0x2a2220, 0x3b312e, 0x1c1615, 0xf1e9e6], 0xa2392a)
            .corner_radius(2.0)
            .border(1.0)
            .control_height(30.0)
            .gap(6.0)
            .button_style(ButtonStyle::Raised)
    }

    /// Blue-grey with round, borderless controls.
    pub fn pebble() -> Self {
        Self::preset([0xe6ebf5, 0xf7f9fd, 0xffffff, 0x17203a], [0x1f2740, 0x2d3757, 0x141a2d, 0xe8ecf8], 0x2f4fc0)
            .corner_radius(14.0)
            .border(0.0)
            .control_height(38.0)
            .gap(10.0)
            .button_style(ButtonStyle::Filled)
    }

    /// Near-black or a warm off-white, thin outlines and a vivid red accent.
    pub fn ember() -> Self {
        Self::preset([0xebe6e3, 0xf7f4f2, 0xfdfcfb, 0x241d1b], [0x121212, 0x1d1d1d, 0x0a0a0a, 0xf2f2f2], 0xff2e2e)
            .accents(Color::hex(0xd92b2b), Color::hex(0xff2e2e))
            .corner_radius(4.0)
            .border(1.0)
            .part(Part::Button, |t, st, s| {
                s.border = t.outline();
                if !st.pressed && !st.hovered {
                    s.gradient = Some(s.fill);
                    s.fill = t.palette.raised.mix(Color::WHITE, if t.palette.is_dark() { 0.045 } else { 0.5 });
                }
            })
            .part(Part::Field, |t, st, s| {
                if !st.focused {
                    s.border = t.outline();
                }
            })
            .part(Part::Panel, |_, _, s| {
                s.border_width = Sides::default();
                s.shadow =
                    Some(Shadow { color: Color::BLACK.fade(0.16), offset: vec2(0.0, 1.0), blur: 3.0, spread: 0.0 });
            })
            .part(Part::Popup, |t, _, s| s.border = t.outline())
            .part(Part::Item, |t, st, s| {
                if st.on {
                    (s.fill, s.text) = (t.palette.accent.fade(0.22), t.palette.ink);
                }
            })
            .part(Part::Row, |t, st, s| {
                if st.on {
                    s.fill = t.palette.accent.fade(if st.hovered { 0.28 } else { 0.22 });
                    (s.border_width, s.radius) = (Sides::default(), Corners::all(2.0));
                }
            })
            .part(Part::Check, |t, st, s| {
                if !st.on && !st.hovered {
                    s.border = t.palette.panel.mix(t.palette.ink, 0.4);
                }
            })
            .part(Part::Track, |t, _, s| s.border = t.outline())
            .part(Part::Groove, |_, _, s| s.padding = Sides::xy(0.0, 1.0))
            .part(Part::Tab, |t, st, s| {
                if !st.on {
                    s.border = t.outline();
                }
            })
            .part(Part::Thumb, |t, st, s| {
                s.padding = Sides::xy(0.0, 3.0);
                s.fill = t.palette.accent.mix(t.palette.ink, if st.hovered || st.pressed { 0.2 } else { 0.0 });
                (s.border_width, s.radius) = (Sides::default(), Corners::all(7.0));
            })
            .part(Part::ScrollThumb, |t, st, s| {
                if !st.hovered && !st.pressed {
                    s.fill = t.palette.panel.mix(t.palette.ink, 0.3);
                }
            })
    }

    /// A quiet line around controls.
    fn outline(&self) -> Color {
        self.palette.panel.mix(self.palette.ink, 0.17)
    }

    pub fn mode(mut self, mode: ColorMode) -> Self {
        self.mode = mode;
        self.resolve(false);
        self
    }

    /// The accent may be shifted a little to stay readable against the background.
    pub fn accent(self, accent: Color) -> Self {
        self.accents(accent, accent)
    }

    /// A different accent for each palette.
    pub fn accents(mut self, light: Color, dark: Color) -> Self {
        self.accents = [light, dark];
        self.resolve(false);
        self
    }

    /// Base tones for light and dark: background, raised surface, field, text.
    pub fn colors(mut self, light: [Color; 4], dark: [Color; 4]) -> Self {
        (self.light, self.dark) = (light, dark);
        self.resolve(false);
        self
    }

    pub(crate) fn light_colors(self, v: [Color; 4]) -> Self {
        let dark = self.dark;
        self.colors(v, dark)
    }

    pub(crate) fn dark_colors(self, v: [Color; 4]) -> Self {
        let light = self.light;
        self.colors(light, v)
    }

    /// Reads a theme from text. The README shows what it looks like.
    ///
    /// To change the theme while the application runs, give the file to
    /// [`Ui::watch_file`](crate::Ui::watch_file).
    ///
    /// ```
    /// # use pleach::prelude::*;
    /// let theme = Theme::parse("base = petrol\n[button:hover]\nfill = mix(raised, accent, 20%)")?;
    /// # Ok::<(), ThemeError>(())
    /// ```
    pub fn parse(text: &str) -> Result<Self, ThemeError> {
        theme_file::parse(text)
    }

    /// Any installed font family, or one added with [`Ui::add_font`](crate::Ui::add_font).
    pub fn font(mut self, family: &str, size: f32) -> Self {
        self.family = family.into();
        self.font_size = size;
        self
    }

    pub fn corner_radius(mut self, v: f32) -> Self {
        self.radius = v;
        self
    }

    pub fn border(mut self, v: f32) -> Self {
        self.border = v;
        self
    }

    pub fn control_height(mut self, v: f32) -> Self {
        self.control_height = v;
        self
    }

    pub fn gap(mut self, v: f32) -> Self {
        self.gap = v;
        self
    }

    pub fn button_style(mut self, v: ButtonStyle) -> Self {
        self.buttons = v;
        self
    }

    pub fn transition(mut self, v: Duration) -> Self {
        self.transition = v;
        self
    }

    /// Changes every widget of a kind. The style starts as the theme has it, so set only what should
    /// differ, for each state if you like. Built-in and own variations come on top of it.
    ///
    /// ```
    /// # use pleach::prelude::*;
    /// let theme = Theme::petrol().part(Part::Button, |theme, state, style| {
    ///     style.radius = 8.0.into();
    ///     if state.hovered {
    ///         style.border = theme.palette.accent;
    ///     }
    /// });
    /// ```
    pub fn part(mut self, part: Part, f: impl Fn(&Theme, State, &mut Style) + 'static) -> Self {
        self.parts.push((part, Rc::new(f)));
        self
    }

    /// Adds or extends a named variation. A node opts in by setting its `variation` to `name`.
    /// `primary`, `flat`, `heading` and `muted` are built in.
    pub fn variation(mut self, name: &str, f: impl Fn(&Theme, Part, State, &mut Style) + 'static) -> Self {
        self.variations.entry(name.into()).or_default().push(Rc::new(f));
        self
    }

    pub fn is_dark(&self, system_dark: bool) -> bool {
        match self.mode {
            ColorMode::System => system_dark,
            ColorMode::Light => false,
            ColorMode::Dark => true,
        }
    }

    pub(crate) fn resolve(&mut self, system_dark: bool) {
        let dark = self.is_dark(system_dark);
        let tones = if dark { self.dark } else { self.light };
        self.palette = Palette::derive(tones, self.accents[usize::from(dark)], dark);
    }

    /// The theme's font at its normal size.
    pub fn body(&self) -> Font {
        Font { family: self.family.clone(), size: self.font_size, bold: false }
    }

    pub(crate) fn font_for(&self, s: &Style) -> Font {
        Font { family: self.family.clone(), size: s.font_size, bold: s.bold }
    }

    /// The style for a part, with the named variation applied.
    pub fn style(&self, part: Part, variation: &str, st: State) -> Style {
        let p = &self.palette;
        let mut s = Style { radius: self.radius.into(), text: p.ink, font_size: self.font_size, ..Style::default() };
        // Fields and toggles need an outline to be visible even in a borderless theme.
        let (border, outline) = (Sides::all(self.border), Sides::all(self.border.max(1.0)));
        match part {
            Part::Button => {
                (s.fill, s.border, s.border_width) = (p.raised, p.edge, border);
                s.padding = Sides::xy(13.0, 0.0);
                match self.buttons {
                    ButtonStyle::Outlined => {}
                    ButtonStyle::Raised => s.lip = 3.0,
                    ButtonStyle::Filled => (s.fill, s.border) = (p.panel.mix(p.ink, 0.13), Color::TRANSPARENT),
                }
                if st.pressed {
                    (s.fill, s.lip) = (p.raised.mix(p.accent, 0.32), 0.0);
                } else if st.hovered {
                    s.fill = p.raised.mix(p.accent, 0.14);
                }
            }
            Part::Field => {
                (s.fill, s.border, s.border_width) = (p.field, p.edge, outline);
                s.padding = Sides::xy(8.0, 0.0);
                if st.focused {
                    s.border = p.accent;
                }
            }
            Part::Panel => {
                (s.fill, s.border, s.border_width) = (p.raised, p.line, border);
                s.padding = Sides::all(self.gap + 4.0);
            }
            Part::Popup => {
                (s.fill, s.border, s.border_width) = (p.field, p.edge, outline);
                s.padding = Sides::all(2.0);
                s.shadow = Some(Color::BLACK.fade(0.28).into());
            }
            Part::Tooltip => {
                (s.fill, s.text, s.radius) = (p.ink, p.panel, self.radius.min(6.0).into());
                s.padding = Sides::xy(8.0, 4.0);
            }
            Part::Item => {
                s.radius = s.radius.inside(2.0);
                s.padding = Sides::xy(8.0, 0.0);
                if st.on {
                    (s.fill, s.text) = (p.accent, p.on_accent);
                } else if st.hovered {
                    s.fill = p.ink.fade(0.09);
                }
            }
            Part::Row => {
                s.radius = s.radius.inside(2.0);
                if st.on {
                    (s.fill, s.border) = (p.accent.fade(0.2), p.accent);
                    s.border_width.left = 3.0;
                    (s.radius.top_left, s.radius.bottom_left) = (0.0, 0.0);
                }
                if st.hovered {
                    s.fill = p.ink.fade(0.09).over(s.fill);
                }
            }
            Part::Label => {}
            Part::Check => {
                (s.fill, s.border, s.border_width) = (p.field, p.edge, outline);
                if st.on {
                    (s.fill, s.border, s.text) = (p.accent, p.accent, p.on_accent);
                } else if st.hovered {
                    s.border = p.ink;
                }
            }
            Part::Track => (s.fill, s.border, s.border_width) = (p.field, p.edge, outline),
            Part::Groove => (s.fill, s.radius) = (p.line, s.radius.at_most(3.0)),
            Part::Progress => s.fill = p.accent,
            Part::Thumb => {
                (s.fill, s.border, s.border_width) = (p.raised, p.accent, Sides::all(2.0));
                if st.hovered || st.pressed {
                    s.fill = p.raised.mix(p.accent, 0.3);
                }
            }
            Part::ScrollThumb => {
                s.fill = if st.pressed {
                    p.accent
                } else if st.hovered {
                    p.ink.mix(p.panel, 0.2)
                } else {
                    p.edge
                };
            }
            Part::Tab => {
                s.radius = Corners::default();
                s.text = if st.on || st.hovered { p.ink } else { p.muted };
                if st.on {
                    s.border = p.accent;
                }
            }
        }
        for (_, f) in self.parts.iter().filter(|(p, _)| *p == part) {
            f(self, st, &mut s);
        }
        if part == Part::Button && matches!(variation, "primary" | "flat") {
            s.gradient = None;
        }
        match (variation, part) {
            ("primary", Part::Button) => {
                (s.fill, s.text, s.border, s.bold) = (p.accent, p.on_accent, p.accent, true);
                if st.pressed {
                    s.fill = p.accent.mix(p.ink, 0.32);
                } else if st.hovered {
                    s.fill = p.accent.mix(p.ink, 0.16);
                }
                s.border = s.fill;
                // Darkening the fill can flip which text colour is readable.
                if s.text.contrast(s.fill) < 3.0 {
                    s.text = if s.text == Color::BLACK { Color::WHITE } else { Color::BLACK };
                }
            }
            ("flat", Part::Button) => {
                (s.border, s.lip) = (Color::TRANSPARENT, 0.0);
                s.fill = p.ink.fade(if st.pressed {
                    0.2
                } else if st.hovered {
                    0.1
                } else {
                    0.0
                });
            }
            ("heading", Part::Label) => (s.bold, s.font_size) = (true, (self.font_size * 1.35).round()),
            ("muted", Part::Label) => s.text = p.muted,
            _ => {}
        }
        for f in self.variations.get(variation).into_iter().flatten() {
            f(self, part, st, &mut s);
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_ledger_with_the_chosen_accent() {
        let t = Theme::default();
        assert_eq!(t.palette.accent, Color::hex(0xe93939));
        assert_eq!((t.font_size, t.radius, t.border), (16.0, 0.0, 2.0));
    }

    #[test]
    fn every_preset_is_readable_in_both_modes() {
        for t in [Theme::ledger(), Theme::petrol(), Theme::brick(), Theme::pebble(), Theme::ember()] {
            for mode in [ColorMode::Light, ColorMode::Dark] {
                let t = t.clone().mode(mode);
                let p = t.palette;
                assert!(p.ink.contrast(p.panel) > 7.0, "{t:?}");
                assert!(p.muted.contrast(p.panel) > 4.5, "{t:?}");
                assert!(p.on_accent.contrast(p.accent) > 4.4, "{t:?}");
                assert!(p.accent.contrast(p.panel) > 3.0, "{t:?}");
                for st in [
                    State::default(),
                    State { hovered: true, ..State::default() },
                    State { pressed: true, ..State::default() },
                ] {
                    for v in ["", "primary", "flat"] {
                        let s = t.style(Part::Button, v, st);
                        let behind = p.panel.mix(Color { a: 255, ..s.fill }, s.fill.a as f32 / 255.0);
                        assert!(s.text.contrast(behind) > 3.0, "{t:?} {v} {st:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn ember_keeps_its_reds_and_readable_rows() {
        let at = |mode| Theme::ember().mode(mode);
        let (light, dark) = (at(ColorMode::Light), at(ColorMode::Dark));
        assert_eq!((light.palette.accent, light.palette.on_accent), (Color::hex(0xd92b2b), Color::WHITE));
        assert_eq!((dark.palette.accent, dark.palette.on_accent), (Color::hex(0xff2e2e), Color::BLACK));
        for t in [light, dark] {
            for (part, behind) in [(Part::Item, t.palette.field), (Part::Row, t.palette.raised)] {
                let s = t.style(part, "", State { on: true, ..State::default() });
                let fill = s.fill.over(behind);
                assert!(s.text.contrast(fill) > 7.0 && t.palette.muted.contrast(fill) > 3.0, "{part:?} {t:?}");
                assert!(fill.contrast(behind) > 1.15, "it can be told apart: {part:?} {t:?}");
            }
            for st in [State::default(), State { hovered: true, ..State::default() }] {
                let s = t.style(Part::Button, "", st);
                assert!(s.text.contrast(s.gradient.unwrap_or(s.fill)) > 7.0);
            }
            // Boxes to tick have to be visible even when empty.
            assert!(t.style(Part::Check, "", State::default()).border.contrast(t.palette.panel) > 1.8);
        }
    }

    #[test]
    fn variations_run_after_the_built_in_style() {
        let t = Theme::ledger().variation("loud", |t, part, _, s| {
            if part == Part::Label {
                s.text = t.palette.accent;
            }
        });
        assert_eq!(t.style(Part::Label, "loud", State::default()).text, t.palette.accent);
        assert_eq!(t.style(Part::Label, "", State::default()).text, t.palette.ink);
    }
}
