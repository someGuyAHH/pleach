//! Buttons of every kind.

use crate::{
    cx::Cx,
    draw::{Icon, Painter},
    geom::{Color, Rect, Vec2, vec2},
    layout::Align,
    signal::Signal,
    theme::{Part, State, Style},
    ui::Ui,
    widget::{Cursor, Event, Handle, Key, MouseButton, Widget},
    widgets::{PopupMenu, activates, settings},
};

/// Turns presses and keys into clicks. Returns (event used, clicked).
fn click(down: &mut bool, cx: &mut Cx, e: &Event) -> (bool, bool) {
    match e {
        Event::Press { button: MouseButton::Left, .. } => {
            *down = true;
            cx.redraw();
            (true, false)
        }
        Event::Release { inside, .. } => {
            cx.redraw();
            (true, std::mem::take(down) && *inside)
        }
        Event::Key(k) if activates(k) => (true, true),
        _ => (false, false),
    }
}

const ICON_GAP: f32 = 7.0;

/// How large an icon is next to text in this style.
pub(super) fn icon_size(s: &Style) -> f32 {
    (s.font_size * 1.25).round()
}

/// Runs something when clicked. Variations: `primary`, `flat`.
#[derive(Clone, Debug, Default)]
pub struct Button {
    text: String,
    icon: Option<Icon>,
    down: bool,
}

impl Button {
    pub const PRESSED: Signal<Button, ()> = Signal::new("pressed");

    pub fn new(text: impl Into<String>) -> Self {
        Button { text: text.into(), icon: None, down: false }
    }

    settings! { into text: String, set_text, get_text; }

    /// Drawn before the text, in the same colour. Without a text, it makes the button square.
    pub fn icon(mut self, v: impl Into<Option<Icon>>) -> Self {
        self.set_icon(v);
        self
    }

    pub fn set_icon(&mut self, v: impl Into<Option<Icon>>) {
        self.icon = v.into();
    }

    pub fn get_icon(&self) -> Option<Icon> {
        self.icon
    }
}

impl Widget for Button {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        // Always measured in bold, so changing the variation does not move its neighbours.
        let s = crate::Style { bold: true, ..cx.style(Part::Button, State::default()) };
        let (text, t) = (cx.shape(&self.text, &s, None).size(), cx.theme());
        let edge = (s.padding + s.border_width).size();
        let h = t.control_height.max(text.y + s.padding.height());
        match self.icon {
            Some(_) if self.text.is_empty() => vec2(h, h),
            Some(_) => vec2(text.x + icon_size(&s) + ICON_GAP - 4.0 + edge.x, h),
            None => vec2(text.x + edge.x, h),
        }
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let st = cx.state();
        let s = cx.style(Part::Button, State { pressed: self.down && st.hovered, ..st });
        let s = cx.smooth_style("body", s);
        p.style(cx.rect(), &s);
        let uneven = vec2(s.padding.left - s.padding.right, s.padding.top - s.padding.bottom);
        let mut r = cx.rect().inset_xy(4.0, 0.0).translate(uneven * 0.5);
        if let Some(icon) = self.icon {
            let size = icon_size(&s);
            let text = if self.text.is_empty() { 0.0 } else { cx.shape(&self.text, &s, None).size().x + ICON_GAP };
            let x = r.x + ((r.w - size - text) / 2.0).max(0.0);
            p.icon(Rect::new(x, r.y, size.min(r.w), r.h), icon, s.text);
            // The text follows the icon, so that they stay in the middle together.
            let start = x + size + ICON_GAP;
            r = Rect { x: start, w: (r.right() - start).max(0.0), ..r };
            return cx.draw_text(p, &self.text, r, &s, Align::Start);
        }
        cx.draw_text(p, &self.text, r, &s, Align::Center);
    }

    fn event(&mut self, cx: &mut Cx, e: &Event) -> bool {
        let (used, clicked) = click(&mut self.down, cx, e);
        if clicked {
            cx.emit(Self::PRESSED, ());
        }
        used
    }

    fn focusable(&self) -> bool {
        true
    }

    fn cursor(&self, _: &Cx, _: Vec2) -> Cursor {
        Cursor::Hand
    }
}

/// `SWITCH` picks between a check box and a switch; everything else is shared.
#[derive(Clone, Debug, Default)]
pub struct Toggle<const SWITCH: bool> {
    text: String,
    on: bool,
    down: bool,
}

/// A box with a tick.
pub type CheckBox = Toggle<false>;
/// A sliding on/off switch.
pub type Switch = Toggle<true>;

impl<const S: bool> Toggle<S> {
    /// Sent with the new value when the user changes it.
    pub const TOGGLED: Signal<Self, bool> = Signal::new("toggled");

    pub fn new(text: impl Into<String>) -> Self {
        Toggle { text: text.into(), ..Self::default() }
    }

    settings! {
        into text: String, set_text, get_text;
        on: bool, set_on, get_on;
    }

    const MARK: Vec2 = if S { vec2(36.0, 20.0) } else { vec2(18.0, 18.0) };
}

impl<const S: bool> Widget for Toggle<S> {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        let s = cx.style(Part::Label, State::default());
        let text = if self.text.is_empty() { 0.0 } else { cx.shape(&self.text, &s, None).size().x + 10.0 };
        vec2(Self::MARK.x + text, (cx.theme().control_height - 6.0).max(22.0))
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let (r, st) = (cx.rect(), cx.state());
        let mut s = cx.style(Part::Check, State { on: self.on, pressed: self.down, ..st });
        let mark = Rect::new(r.x, r.y + (r.h - Self::MARK.y) / 2.0, Self::MARK.x, Self::MARK.y).snapped(cx.ui.scale());
        let on = cx.smooth("on", if self.on { 1.0 } else { 0.0 });
        if S {
            s.radius = s.radius.map(|r| (r * 2.0).min(mark.h / 2.0));
            if !self.on {
                s.text = cx.theme().palette.edge;
            }
            let s = cx.smooth_style("body", s);
            p.style(mark, &s);
            let knob = Rect::new(mark.x + 3.0 + on * (mark.w - 20.0), mark.y + 3.0, 14.0, 14.0);
            p.rounded(knob, s.radius.inside(3.0).into(), s.text, Color::TRANSPARENT, 0.0);
        } else {
            s.radius = s.radius.at_most(6.0);
            let tick = cx.style(Part::Check, State { on: true, ..st }).text.fade(on);
            let s = cx.smooth_style("body", s);
            p.style(mark, &s);
            if on > 0.0 {
                let at = |x: f32, y: f32| mark.pos() + vec2(x, y);
                p.polyline(&[at(4.5, 9.5), at(7.7, 12.7), at(13.5, 5.8)], 2.2, tick);
            }
        }
        let label = cx.style(Part::Label, st);
        let x = mark.right() + 8.0;
        cx.draw_text(p, &self.text, Rect::new(x, r.y, r.right() - x, r.h), &label, Align::Start);
    }

    fn event(&mut self, cx: &mut Cx, e: &Event) -> bool {
        let (used, clicked) = click(&mut self.down, cx, e);
        if clicked {
            self.on = !self.on;
            cx.redraw();
            cx.emit(Self::TOGGLED, self.on);
        }
        used
    }

    fn focusable(&self) -> bool {
        true
    }

    fn cursor(&self, _: &Cx, _: Vec2) -> Cursor {
        Cursor::Hand
    }
}

/// Shows the current choice and opens a menu with the others.
#[derive(Clone, Debug, Default)]
pub struct OptionButton {
    items: Vec<String>,
    selected: Option<usize>,
}

impl OptionButton {
    /// Sent with the index the user picked.
    pub const ITEM_SELECTED: Signal<OptionButton, usize> = Signal::new("item_selected");

    /// Starts with the first item selected.
    pub fn new<T: Into<String>>(items: impl IntoIterator<Item = T>) -> Self {
        Self::default().items(items).selected(0)
    }

    pub fn items<T: Into<String>>(mut self, items: impl IntoIterator<Item = T>) -> Self {
        self.set_items(items);
        self
    }

    pub fn set_items<T: Into<String>>(&mut self, items: impl IntoIterator<Item = T>) {
        self.items = items.into_iter().map(Into::into).collect();
    }

    pub fn get_items(&self) -> &[String] {
        &self.items
    }

    settings! { into selected: Option<usize>, set_selected, get_selected; }

    /// The text of the current choice.
    pub fn selected_text(&self) -> Option<&str> {
        self.selected.and_then(|i| self.items.get(i)).map(String::as_str)
    }

    fn open(&self, cx: &mut Cx) {
        let me: Handle<OptionButton> = cx.handle();
        let menu = cx.popup(cx.rect(), PopupMenu::new(self.items.iter().cloned()).current(self.selected));
        cx.ui.connect(menu, PopupMenu::ITEM_SELECTED, move |ui: &mut Ui, i| {
            if ui.contains(me) {
                ui[me].selected = Some(i);
                ui.emit(me, Self::ITEM_SELECTED, i);
            }
        });
    }
}

impl Widget for OptionButton {
    fn min_size(&mut self, cx: &mut Cx) -> Vec2 {
        let (s, t) = (cx.style(Part::Button, State::default()), cx.theme());
        let widest = self.items.iter().map(|i| cx.shape(i, &s, None).size().x).fold(0.0, f32::max);
        let font = t.font_for(&s);
        let h = t.control_height.max(font.line_height() + s.padding.height());
        vec2(widest + s.padding.width() + 18.0, h)
    }

    fn draw(&mut self, cx: &mut Cx, p: &mut Painter) {
        let (r, s) = (cx.rect(), cx.style(Part::Button, cx.state()));
        let s = cx.smooth_style("body", s);
        p.style(r, &s);
        let text = self.selected_text().unwrap_or_default().to_owned();
        cx.draw_text(
            p,
            &text,
            Rect::new(r.x + s.padding.left - 2.0, r.y, r.w - s.padding.width() - 14.0, r.h),
            &s,
            Align::Start,
        );
        let c = vec2(r.right() - s.padding.right - 4.0, r.center().y + 2.0);
        p.polyline(&[c + vec2(-5.0, -4.0), c + vec2(0.0, 1.0), c + vec2(5.0, -4.0)], 2.0, s.text);
    }

    fn event(&mut self, cx: &mut Cx, e: &Event) -> bool {
        let open = match e {
            Event::Press { button: MouseButton::Left, .. } => true,
            Event::Key(k) => activates(k) || matches!(k.key, Key::Down | Key::Up),
            _ => false,
        };
        if open && !self.items.is_empty() {
            self.open(cx);
        }
        open
    }

    fn focusable(&self) -> bool {
        true
    }

    fn cursor(&self, _: &Cx, _: Vec2) -> Cursor {
        Cursor::Hand
    }
}
