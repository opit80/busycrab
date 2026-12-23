//! Colours and small controls, matching tray/Panel.xaml.
use crate::motion::{self, Hover, Slide, key};
use gpui::{
    App, Bounds, Div, ElementId, FocusHandle, FontFeatures, FontWeight, Hsla, Keystroke, Pixels, Rgba, Role,
    SharedString, Stateful, Toggled, Window, canvas, div, prelude::*, px, relative, rgb, rgba,
};
use gpui_component::{Theme, ThemeMode};
use std::cell::RefCell;
use std::rc::Rc;

pub const PADDING: Pixels = px(26.);
/// Wider than this the charts and lines of text only get longer, not better.
const MAX_CONTENT: Pixels = px(1080.);

pub const BACK: u32 = 0x262624;
pub const SIDE: u32 = 0x1f1e1d;
pub const TEXT: u32 = 0xfaf9f5;
pub const SOFT: u32 = 0xc9c6bc;
pub const MUTED: u32 = 0xa8a59b;
/// The label of something that is not chosen.
pub const OFF: u32 = 0xb3b0a6;
pub const ACCENT: u32 = 0xd97757;
pub const LINK: u32 = 0xe8a088;
pub const GREEN: u32 = 0x6cc08b;
pub const YELLOW: u32 = 0xe3b341;
pub const GREY: u32 = 0x8a8880;
/// A selected chip.
pub const CHOSEN: u32 = 0x6b3a28;
const CHOSEN_HOVER: u32 = 0x7d4632;
pub const ON_CHOSEN: u32 = 0xffe9e0;
/// The card in the left column.
pub const CARD: u32 = 0x2c2b29;
pub const RAIL: u32 = 0x3a3936;
/// White at 5, 8 and 11 percent, over any surface.
pub const FILL: u32 = 0xffffff0c;
pub const CLEAR: u32 = 0xffffff00;
pub const FILL_HOVER: u32 = 0xffffff14;
const FILL_STRONG: u32 = 0xffffff1c;

pub fn theme(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |t| {
        let color = |c: u32| Hsla::from(rgb(c));
        t.font_family = "Segoe UI Variable Text".into();
        t.font_size = px(13.);
        t.background = color(BACK);
        t.foreground = color(TEXT);
        t.muted_foreground = color(MUTED);
        t.input = gpui::transparent_black();
        t.ring = color(ACCENT);
        t.focus_ring = false;
        t.radius = px(7.);
        t.caret = color(TEXT);
        t.selection = Hsla::from(rgb(ACCENT)).opacity(0.5);
        t.scrollbar = gpui::transparent_black();
        t.scrollbar_thumb = color(0x5c5a53);
        t.scrollbar_thumb_hover = color(0x7a776e);
    });
}

/// The column of the card.
pub fn side_width(window: &Window) -> Pixels {
    (window.viewport_size().width * 0.34).clamp(px(264.), px(372.))
}

/// Room for a page's content at the current window size.
pub fn content_width(window: &Window) -> Pixels {
    (window.viewport_size().width - side_width(window) - PADDING * 2.).min(MAX_CONTENT)
}

/// How many equal columns, `most` at best, hold the longest of these labels on one line with `room`
/// beside it.
pub fn columns<'a>(labels: impl Iterator<Item = &'a str>, room: f32, width: Pixels, most: usize) -> u16 {
    let widest = labels.map(length).fold(0., f32::max) + room;
    (1..=most).rev().find(|n| f32::from(width) / *n as f32 >= widest).unwrap_or(1) as u16
}

/// About how long a text is on one line.
pub fn length(text: &str) -> f32 {
    // East Asian letters are twice as wide.
    text.chars().map(|c| if c > '\u{2e80}' { 13.5 } else { 7. }).sum()
}

thread_local! {
    /// The control the keyboard reached last and, until the page has scrolled to it, where it is.
    static REACHED: RefCell<(Option<FocusHandle>, Option<Bounds<Pixels>>)> = const { RefCell::new((None, None)) };
}

/// Between the edge of a tab and its word.
pub const TAB_PADDING: Pixels = px(11.);

/// Goes into a `relative` control: tells the page when the keyboard reaches it, so the page can scroll there.
pub fn reach(focus: FocusHandle) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            if focus.is_focused(window) && window.last_input_was_keyboard() {
                REACHED.with_borrow_mut(|(last, place)| {
                    if last.as_ref() != Some(&focus) {
                        (*last, *place) = (Some(focus.clone()), Some(bounds));
                    }
                });
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset_0()
}

/// Ends a part of the window that never scrolls: what the keyboard reached in it moves nothing.
pub fn unmoved() -> impl IntoElement {
    canvas(
        |_, _, _| {
            reached();
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_0()
}

/// Where the page has to scroll to, once per control reached.
pub fn reached() -> Option<Bounds<Pixels>> {
    REACHED.with_borrow_mut(|(_, place)| place.take())
}

/// The keyboard focus of the control with this id, for as long as it is shown.
fn focus(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window.use_keyed_state(key(id.clone(), "focus"), cx, |_, cx| cx.focus_handle()).read(cx).clone()
}

/// Something to press: reachable with the keyboard, pressed with Enter or Space, with a ring only for
/// the keyboard. A press shows at once; the pointer above it comes back as a number from 0 to 1.
pub fn press(id: impl Into<ElementId>, role: Role, window: &mut Window, cx: &mut App) -> (Stateful<Div>, f32) {
    let id = id.into();
    let focus = focus(&id, window, cx).tab_stop(!motion::is_still());
    press_with(id, role, focus, window, cx)
}

fn press_with(
    id: ElementId,
    role: Role,
    focus: FocusHandle,
    window: &mut Window,
    cx: &mut App,
) -> (Stateful<Div>, f32) {
    let hover = Hover::new(id.clone(), window, cx);
    let name = id.clone();
    let element = div()
        .debug_selector(move || name.to_string())
        .id(id)
        .role(role)
        .track_focus(&focus.clone().tab_index(0))
        .relative()
        .cursor_pointer()
        .border_1()
        .border_color(gpui::transparent_black())
        .focus_visible(|s| s.border_color(rgb(LINK)))
        .active(|s| s.opacity(0.72))
        .child(reach(focus));
    (hover.on(element), hover.t)
}

/// White that gets stronger under the pointer.
pub fn veil(from: u32, to: u32, t: f32) -> Rgba {
    let (from, to) = (rgba(from), rgba(to));
    Rgba { a: from.a + (to.a - from.a) * t, ..to }
}

type Follows = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// One of a group is chosen: one stop for the Tab key, the arrow keys go from item to item, and the
/// background glides to the choice.
pub struct Choice {
    slide: Slide,
    focus: Rc<[FocusHandle]>,
    /// What Tab reaches.
    stop: usize,
    chosen: Option<usize>,
    /// How many items the first row has; the up and down keys count from there.
    first: usize,
    follows: Option<Follows>,
}

impl Choice {
    pub fn new(
        id: impl Into<ElementId>,
        count: usize,
        chosen: Option<usize>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let id = id.into();
        let slide = Slide::new(id.clone(), count, chosen, window, cx);
        let focus: Rc<[_]> = (0..count).map(|i| focus(&(id.clone(), i.to_string()).into(), window, cx)).collect();
        // Where the arrow keys have led, so that Tab leaves the group from there.
        let stop = focus.iter().position(|f| f.is_focused(window)).or(chosen).unwrap_or(0);
        Self { slide, focus, stop, chosen, first: 1, follows: None }
    }

    /// For a grid whose rows are all alike.
    pub fn even(self, columns: usize) -> Self {
        Self { first: columns, ..self }
    }

    /// An arrow key also chooses the item it leads to, where that changes nothing but the view.
    pub fn follows(self, choose: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        Self { follows: Some(Rc::new(choose)), ..self }
    }

    /// Makes `group` the frame of the items. `columns`: how far the up and down keys go in a grid.
    pub fn group(&self, group: Stateful<Div>, columns: usize, color: u32, rest: u32) -> Stateful<Div> {
        self.keys(group.relative().child(self.slide.host(color, rest, px(7.))), columns)
    }

    /// Like `group` with a line under the chosen item instead of a background.
    pub fn tabs(&self, group: Stateful<Div>, line: f32) -> Stateful<Div> {
        self.keys(group.relative().child(self.slide.line(ACCENT, line, TAB_PADDING)), 1)
    }

    pub fn keys(&self, group: Stateful<Div>, columns: usize) -> Stateful<Div> {
        let (focus, first, follows) = (self.focus.clone(), self.first, self.follows.clone());
        group.on_key_down(move |event, window, cx| {
            let Some(at) = focus.iter().position(|f| f.is_focused(window)) else { return };
            if let Some(to) = arrow(&event.keystroke, at, focus.len(), columns, first) {
                focus[to].focus(window, cx);
                if let Some(choose) = &follows {
                    choose(&to, window, cx);
                }
                cx.stop_propagation();
            }
        })
    }

    /// The bare item; the caller gives it its look and its click.
    pub fn item(
        &self,
        index: usize,
        id: impl Into<ElementId>,
        label: &str,
        role: Role,
        window: &mut Window,
        cx: &mut App,
    ) -> (Stateful<Div>, f32, f32) {
        let id = id.into();
        let on = self.chosen == Some(index);
        let t = motion::ease(key(id.clone(), "on"), if on { 1. } else { 0. }, motion::QUICK, window, cx);
        let focus = self.focus[index].clone().tab_stop(index == self.stop && !motion::is_still());
        let (item, hover) = press_with(id, role, focus, window, cx);
        (item.aria_label(label.to_owned()).aria_selected(on).child(self.slide.mark(index)), t, hover)
    }
}

/// Where an arrow key leads from item `at` of `count` in a grid with `first` items in its first row.
fn arrow(key: &Keystroke, at: usize, count: usize, columns: usize, first: usize) -> Option<usize> {
    if key.modifiers.modified() {
        return None;
    }
    let to = match key.key.as_str() {
        "left" => at.checked_sub(1)?,
        "right" => at + 1,
        "up" if at < first => return None,
        // The first row may be shorter than the others.
        "up" if at < first + columns => (at - first).min(first - 1),
        "up" => at - columns,
        "down" if at < first => first + at,
        "down" => at + columns,
        "home" => 0,
        "end" => count - 1,
        _ => return None,
    };
    (to < count).then_some(to)
}

/// Draws ✓ the same way in every language.
pub const SYMBOLS: &str = "Segoe UI Symbol";

pub fn heading(text: &str) -> Div {
    div().text_size(px(12.)).text_color(rgb(MUTED)).child(text.to_owned())
}

/// Small print next to a chart.
pub fn note(text: &str) -> Div {
    heading(text).text_size(px(11.)).line_height(px(18.))
}

/// A number from `motion::number`.
pub fn counting((text, opacity): (String, f32)) -> Div {
    numbers(text).opacity(opacity)
}

pub fn tabular() -> FontFeatures {
    FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
}

/// Digits of equal width, so a counting number does not shake.
pub fn numbers(text: String) -> Div {
    div().font_features(tabular()).child(text)
}

pub fn strong(text: &str) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(text.to_owned())
}

/// A row of chips that wraps.
pub fn chips() -> Div {
    div().flex().flex_wrap().gap(px(6.))
}

/// A chip that is on or off; the colour pops in from its middle.
pub fn chip(id: impl Into<ElementId>, label: &str, on: bool, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let id = id.into();
    let t = motion::flip(key(id.clone(), "on"), on, window, cx);
    let (chip, hover) = press(id, Role::Button, window, cx);
    chip.aria_label(label.to_owned())
        .aria_toggled(toggled(on))
        .min_h(px(28.))
        .px(px(10.))
        .py(px(3.))
        .rounded(px(7.))
        .flex()
        .items_center()
        .bg(veil(FILL, FILL_STRONG, hover))
        .text_color(motion::mix(OFF, ON_CHOSEN, t))
        .child(
            div()
                .absolute()
                .inset(px(5. * (1. - t) - 1.))
                .rounded(px(7.))
                .bg(motion::mix(CHOSEN, CHOSEN_HOVER, hover))
                .opacity(t.clamp(0., 1.)),
        )
        .child(div().relative().child(label.to_owned()))
}

/// One item of a `Choice` in a row or a grid.
pub fn segment(
    choice: &Choice,
    index: usize,
    id: impl Into<ElementId>,
    label: &str,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let (item, t, hover) = choice.item(index, id, label, Role::RadioButton, window, cx);
    item.min_h(px(24.))
        .px(px(9.))
        .py(px(1.))
        .rounded(px(7.))
        .flex()
        .items_center()
        .bg(veil(CLEAR, FILL_HOVER, hover * (1. - t)))
        // The background that glides knows its place from the second frame on.
        .when(choice.slide.at.is_none() && choice.chosen == Some(index), |s| s.bg(rgb(CHOSEN)))
        .text_color(motion::mix(OFF, ON_CHOSEN, t.max(hover * 0.6)))
        .child(label.to_owned())
}

/// The dark well the segments of one group sit in, as high as a chip.
pub fn segments(id: &'static str, label: &str) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::RadioGroup)
        .aria_label(label.to_owned())
        .flex()
        .flex_wrap()
        .p(px(2.))
        .rounded(px(8.))
        .bg(rgba(FILL))
}

/// A quiet text button.
pub fn button(id: impl Into<ElementId>, label: &str, fill: u32, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let (button, hover) = press(id, Role::Button, window, cx);
    button
        .aria_label(label.to_owned())
        .min_h(px(32.))
        .px(px(11.))
        .py(px(4.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .bg(veil(fill, fill + (FILL_HOVER - CLEAR), hover))
        .child(label.to_owned())
}

pub fn switch(id: impl Into<ElementId>, label: &str, on: bool, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let id = id.into();
    let (switch, hover) = press(id.clone(), Role::Switch, window, cx);
    switch
        .aria_label(label.to_owned())
        .aria_toggled(toggled(on))
        .rounded(px(16.))
        .p(px(5.))
        .child(track(id, on, hover, window, cx))
}

/// A whole line that works as one switch.
pub fn switch_row(id: impl Into<ElementId>, label: &str, on: bool, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let id = id.into();
    let (row, hover) = press(id.clone(), Role::Switch, window, cx);
    row.aria_label(label.to_owned())
        .aria_toggled(toggled(on))
        .min_h(px(38.))
        .mx(px(-10.))
        .px(px(9.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .bg(veil(CLEAR, FILL_HOVER, hover))
        .child(div().min_w_0().child(label.to_owned()))
        .child(track(id, on, hover, window, cx))
}

/// The box that holds the rows of one group.
pub fn sheet() -> Div {
    div().flex().flex_col().rounded(px(11.)).bg(rgba(FILL)).overflow_hidden()
}

/// What a row of a sheet says: its name and what it does.
pub fn said(label: &str, note: &str, bright: Rgba, soft: Rgba) -> Div {
    let note = (!note.is_empty()).then(|| {
        div()
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(soft)
            .line_clamp(2)
            .text_ellipsis()
            .child(note.to_owned())
    });
    div().flex_1().min_w_0().line_height(px(18.)).text_color(bright).child(label.to_owned()).children(note)
}

/// Between two rows of a sheet.
pub fn hairline() -> Div {
    div().absolute().top(px(-1.)).left(px(11.)).right(px(11.)).h(px(1.)).bg(rgba(0xffffff0f))
}

/// A row of a sheet that works as one switch. `lit`: from 0 to 1 while the card shows what it is about.
pub fn option(
    id: impl Into<ElementId>,
    toggle: &crate::model::Toggle,
    first: bool,
    lit: f32,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let id = id.into();
    let on = toggle.checked;
    let t = motion::ease(key(id.clone(), "bright"), if on { 1. } else { 0. }, motion::QUICK, window, cx);
    let (row, hover) = press(id.clone(), Role::Switch, window, cx);
    row.aria_label(format!("{}: {}", toggle.label, toggle.note))
        .aria_toggled(toggled(on))
        .min_h(px(48.))
        .px(px(11.))
        .py(px(6.))
        .rounded(px(9.))
        .flex()
        .items_center()
        .gap(px(12.))
        .bg(veil(CLEAR, FILL_HOVER, hover))
        .when(!first, |s| s.child(hairline()))
        .when(lit > 0., |s| {
            s.child(
                div()
                    .absolute()
                    .left(px(1.))
                    .top(px(12.))
                    .bottom(px(12.))
                    .w(px(3.))
                    .rounded_full()
                    .bg(rgb(ACCENT))
                    .opacity(lit),
            )
        })
        .child(said(&toggle.label, &toggle.note, motion::mix(OFF, TEXT, t), rgb(MUTED)))
        .child(track(id, on, hover, window, cx))
}

/// The knob stretches on its way across.
fn track(id: ElementId, on: bool, hover: f32, window: &mut Window, cx: &mut App) -> Div {
    let t = motion::flip(key(id, "on"), on, window, cx);
    let color = motion::mix(0x55534d, ACCENT, t);
    let color = Rgba { r: color.r + 0.05 * hover, g: color.g + 0.05 * hover, b: color.b + 0.05 * hover, a: 1. };
    let width = 14. + 6. * (1. - (2. * t - 1.).abs()).max(0.);
    div().flex_none().w(px(36.)).h(px(20.)).rounded_full().bg(color).relative().child(
        div()
            .absolute()
            .top(px(3.))
            .left(px(3. + (30. - width) * t))
            .w(px(width))
            .h(px(14.))
            .rounded_full()
            .bg(gpui::white()),
    )
}

fn toggled(on: bool) -> Toggled {
    if on { Toggled::True } else { Toggled::False }
}

pub fn bar(share: f32, height: Pixels, color: u32) -> Div {
    let share = if share.is_finite() { share.clamp(0., 1.) } else { 0. };
    div()
        .h(height)
        .w_full()
        .rounded_full()
        .bg(rgb(RAIL))
        .child(div().h_full().w(relative(share)).rounded_full().bg(rgb(color)))
}

/// The system font first, then the East Asian one that fits the language: a Chinese font draws
/// some Japanese characters the wrong way.
pub fn font(lang: &str) -> gpui::Font {
    let mut font = gpui::font(SharedString::from("Segoe UI Variable Text"));
    let east = match lang {
        "ja" => "Yu Gothic UI",
        "ko" => "Malgun Gothic",
        "zh" => "Microsoft YaHei UI",
        _ => return font,
    };
    font.fallbacks = Some(gpui::FontFallbacks::from_fonts(vec![east.into()]));
    font
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_keys_walk_a_row_and_a_grid() {
        let go = |keys: &'static str, at, columns| arrow(&Keystroke::parse(keys).unwrap(), at, 17, columns, 1);
        assert_eq!((go("right", 3, 1), go("left", 3, 1), go("down", 3, 1)), (Some(4), Some(2), Some(4)));
        assert_eq!((go("left", 0, 1), go("right", 16, 1), go("up", 0, 4)), (None, None, None));
        // The first language has a row of its own above the grid.
        assert_eq!((go("down", 0, 4), go("up", 2, 4), go("down", 2, 4)), (Some(1), Some(0), Some(6)));
        assert_eq!((go("down", 15, 4), go("home", 9, 4), go("end", 9, 4)), (None, Some(0), Some(16)));
        assert_eq!(go("ctrl-right", 3, 1), None);
        // All rows alike.
        let go = |keys: &'static str, at| arrow(&Keystroke::parse(keys).unwrap(), at, 17, 5, 5);
        assert_eq!((go("up", 3), go("down", 3), go("up", 8), go("up", 16)), (None, Some(8), Some(3), Some(11)));
        assert_eq!((go("down", 11), go("down", 12), go("right", 4)), (Some(16), None, Some(5)));
    }
}
