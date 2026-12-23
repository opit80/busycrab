//! Draws the blocks where the arrangement has them, and while the user arranges them their frames, the
//! tray with the hidden ones and the one in the hand.
use crate::Page;
use crate::arrange::{Phase, chip, tab};
use crate::layout::{HIDDEN, SIDE, rows};
use crate::model::Block;
use crate::motion::{self, Settle, key};
use crate::pages::{animations, card, preview, settings, stats};
use crate::replica::Tip;
use crate::view::{Busycrab, Reset};
use crate::{side, ui};
use gpui::{
    AnyElement, BoxShadow, Context, Div, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Role,
    SharedString, Stateful, Window, canvas, div, point, prelude::*, px, rgb, rgba, size,
};

/// Between two halves, and between two blocks while their frames are drawn.
const HALVES: Pixels = px(32.);
/// A block narrower than this would only wrap; it takes the whole width instead.
const LEAST: Pixels = px(270.);
/// What a frame looks like on a page and in the column, and in the hand.
const FRAME: u32 = 0x2b2b29;
const FRAME_SIDE: u32 = 0x242322;
const LIFTED: u32 = 0x363633;
const RIM: u32 = 0x3b3a37;
const ENTRY: u32 = 0x3b3a37;
const ENTRY_HIGH: f32 = 30.;

/// These wait for stats.json.
pub fn counts(id: &str) -> bool {
    matches!(id, "daily" | "calendar" | "models" | "highlights" | "hours" | "week")
}

/// Two halves of a room, or none where they would be too narrow.
fn half(room: Pixels) -> Option<Pixels> {
    Some((room - HALVES) / 2.).filter(|w| *w >= LEAST)
}

fn width_of(block: &Block, room: Pixels) -> Pixels {
    half(room).filter(|_| block.half && block.halves).unwrap_or(room)
}

impl Busycrab {
    pub fn column_width(&self, window: &Window) -> Pixels {
        ui::side_width(window) - px(side::PADDING * 2.)
    }

    fn room(&self, place: &str, window: &Window) -> Pixels {
        if place == SIDE { self.column_width(window) } else { ui::content_width(window) }
    }

    /// `None` while there is nothing to show in it.
    fn part(&self, id: &str, width: Pixels, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let panel = self.panel.as_ref()?;
        let stats = self.stats.as_deref();
        Some(match id {
            "status" => side::visibility(self, panel, window, cx),
            "numbers" if !panel.stats.is_empty() => side::numbers(&panel.stats, window, cx),
            "rank" => side::badge(stats?.rank.as_ref()?, window, cx),
            "preview" => preview::render(self, panel, width, window, cx)?,
            "lines" => card::group(&panel.chips, width, window, cx),
            "tone" => card::tone(&panel.tone, window, cx),
            "look" => card::group(&panel.look, width, window, cx),
            "title" => card::field(self, panel, "appName", window, cx)?,
            "own" => {
                let field = card::field(self, panel, "ownLine", window, cx);
                div().children(field).child(card::variables(panel, window, cx))
            }
            "scenes" => animations::render(self, panel, width, window, cx),
            "daily" => self.chart.clone().update(cx, |chart, cx| chart.bars(width, window, cx))?,
            "calendar" => {
                let alone = !self.layout.at(self.page.name()).any(|b| b.id == "daily");
                self.chart.clone().update(cx, |chart, cx| chart.calendar(width, alone, window, cx))?
            }
            "models" => self.chart.clone().update(cx, |chart, cx| chart.models(width, window, cx))?,
            "highlights" => stats::tiles(&stats?.tiles, window, cx),
            "hours" => stats::bars(&stats?.hours, self.hour, width, window, cx),
            "week" => stats::table(&stats?.week),
            "general" => settings::switches(panel, window, cx),
            "language" => settings::language(self, panel, width, window, cx),
            "doctor" => settings::troubleshooter(self, panel, window, cx),
            _ => return None,
        })
    }

    /// Between a block and the one above it.
    fn gap(&self, place: &str, above: Option<&str>, id: &str, window: &Window) -> Pixels {
        let gap = match (place, above) {
            (SIDE, _) => {
                let small = |id: &str| matches!(id, "status" | "numbers" | "rank");
                let low = window.viewport_size().height < px(600.);
                match (low, small(id) && above.is_none_or(small)) {
                    (true, true) => 10.,
                    (false, true) | (true, false) => 14.,
                    (false, false) => 24.,
                }
            }
            (_, None) => return px(0.),
            // Two views of the same days.
            (_, Some("daily")) if id == "calendar" => 20.,
            ("stats", _) => 40.,
            ("settings", _) => 30.,
            _ => 26.,
        };
        let framed = if place == SIDE { px(24.) } else { HALVES };
        if self.arrange.on { px(gap).max(framed) } else { px(gap) }
    }

    /// The rows of a place, from top to bottom.
    pub fn stand(&self, place: &str, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let room = self.room(place, window);
        let blocks = self.layout.at(place).filter_map(|block| {
            let width = width_of(block, room);
            let drawn = self.block(block, width, window, cx)?;
            Some((block, width, drawn))
        });
        let blocks = blocks.collect::<Vec<_>>();
        let mut above = None;
        let mut list = Vec::new();
        for row in rows(blocks, |(_, width, _)| *width < room) {
            let first = row[0].0.id.as_str();
            let gap = self.gap(place, above, first, window);
            // The free space of the column lies around its larger blocks and below the switch.
            let small = |id: &str| matches!(id, "numbers" | "rank");
            let free = place == SIDE && (!small(first) || !above.is_some_and(small));
            above = Some(first);
            let cells = row.into_iter().map(|(_, _, drawn)| drawn);
            let row = div().flex_none().flex().items_start().gap(HALVES).children(cells);
            let row = div()
                .flex_shrink_0()
                .when(free, |s| s.flex_grow(1.))
                .mt(gap)
                .flex()
                .flex_col()
                .justify_end()
                .child(row);
            list.push(row.into_any_element());
        }
        if self.arrange.on && list.is_empty() {
            list.push(vacant(px(120.)).mt(self.gap(place, None, "", window)).into_any_element());
        }
        list
    }

    /// How much of the arranging shows, from 0 to 1.
    pub fn arranging(&self, window: &mut Window, cx: &mut Context<Self>) -> f32 {
        motion::ease(key("arrange", "on"), if self.arrange.on { 1. } else { 0. }, motion::CALM, window, cx)
    }

    fn block(&self, block: &Block, width: Pixels, window: &mut Window, cx: &mut Context<Self>) -> Option<Settle> {
        let (id, on) = (&block.id, self.arrange.on);
        let name = SharedString::from(id.clone());
        // A new width is a new layout for what is around it, but the block itself gets there in between.
        let drawn = motion::settle(key(name.clone(), "width"), width, true, window, cx);
        // Out of nowhere, but not together with the whole page.
        let opens = block.place != SIDE && self.entrance(window, cx).1 < 1.;
        let come = motion::still(!on || opens, || motion::enter(key(name.clone(), "come"), motion::CALM, window, cx));
        let content = motion::still(on, || self.part(id, drawn, window, cx));
        // An older service has no word for a block it does not know.
        if content.is_none() && (!on || block.label.is_empty()) {
            return None;
        }
        let content = content.unwrap_or_else(|| ui::heading(&block.label).min_h(px(24.)));
        let held = self.held().is_some_and(|h| h.id == *id);
        let t = self.arranging(window, cx);
        let out = self.outset(id);
        let color = if block.place == SIDE { FRAME_SIDE } else { FRAME };
        let frame = (t > 0.).then(|| {
            let frame = div().absolute().top(-out).bottom(-out).left(-out).w(drawn + out * 2.).rounded(px(14.));
            if held {
                // Opens where the block would go now.
                let slot = SharedString::from(format!("slot-{id}-{}", self.layout.index(id)));
                frame.child(vacant(px(0.)).size_full()).opacity(motion::enter(
                    key(slot, "on"),
                    motion::CALM,
                    window,
                    cx,
                ))
            } else {
                frame.bg(rgb(color)).border_1().border_color(rgb(RIM)).opacity(t * come)
            }
        });
        let body = div()
            .relative()
            .flex_none()
            .w(width)
            .children(frame)
            .child(
                div()
                    .relative()
                    .w(drawn)
                    .when(come < 1., |s| s.opacity(come))
                    .when(held, |s| s.invisible())
                    .child(content),
            )
            .when(on, |s| s.child(self.cover(id, &block.label, cx).inset(-out).rounded(px(14.))))
            .when(on && !held, |s| s.child(self.tools(block, drawn, out, t, window, cx)));
        let ground = if block.place == SIDE { SIDE } else { "page" };
        Some(Settle::new(name, ground, &self.arrange.places, body).jumps(held))
    }

    /// Lies over something that can be moved, so nothing below it can be pressed.
    fn cover(&self, id: &str, label: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let (grab, keys, focus) = (id.to_owned(), id.to_owned(), self.arrange.focus.get(id));
        div()
            .id(SharedString::from(format!("cover-{id}")))
            .role(Role::Button)
            .aria_label(label.to_owned())
            .absolute()
            .block_mouse_except_scroll()
            .cursor_grab()
            .border_1()
            .border_color(gpui::transparent_black())
            .hover(|s| s.bg(rgba(0xffffff08)))
            .focus_visible(|s| s.border_color(rgb(ui::LINK)))
            .when_some(focus, |s, focus| s.track_focus(focus).child(ui::reach(focus.clone())))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| this.grab(&grab, event.position, cx)),
            )
            // A tap can be over before the window has drawn its ears.
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, window, cx| this.let_go(true, window, cx)))
            .on_key_down(cx.listener(move |this, event, window, cx| this.arrange_key(&keys, event, window, cx)))
    }

    /// The buttons on the upper edge of a frame, which is `width` wide for now.
    fn tools(
        &self,
        block: &Block,
        width: Pixels,
        out: Pixels,
        t: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = self.panel.as_ref().map(|p| p.layout.text.clone()).unwrap_or_default();
        let bar = || div().w(px(9.)).h(px(1.5)).rounded_full().bg(rgb(ui::TEXT));
        let room = self.room(&block.place, window);
        let turn = (block.halves && half(room).is_some()).then(|| {
            // What it turns into: one part of two, or one over the whole width.
            let part = |on: bool| {
                div().w(px(4.)).h(px(9.)).rounded(px(1.5)).bg(rgba(if on { 0xfaf9f5ff } else { 0xfaf9f560 }))
            };
            let sign = if width_of(block, room) < room {
                div().w(px(10.)).h(px(9.)).rounded(px(1.5)).bg(rgb(ui::TEXT))
            } else {
                div().flex().gap(px(2.)).child(part(true)).child(part(false))
            };
            let id = block.id.clone();
            tool(&format!("width-{id}"), &words.width, sign, window, cx)
                .on_click(cx.listener(move |this, _, window, cx| this.turn(&id, window, cx)))
        });
        let hide = (!block.fixed).then(|| {
            let id = block.id.clone();
            tool(&format!("hide-{id}"), &words.hide, bar(), window, cx)
                .on_click(cx.listener(move |this, _, window, cx| this.hide(&id, window, cx)))
        });
        let row = div().absolute().top(-out - px(7.)).left(-out).w(width + out * 2. - px(6.)).opacity(t);
        row.flex().justify_end().gap(px(4.)).children(turn).children(hide)
    }

    /// Lies over a tab while tabs can be moved.
    pub fn tab_tools(
        &self,
        page: Page,
        label: &str,
        t: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let hide = self.panel.as_ref().map(|p| p.layout.text.hide.clone()).unwrap_or_default();
        let fixed = self.layout.tab(page.name()).is_none_or(|t| t.fixed);
        let sign = div().w(px(7.)).h(px(1.5)).rounded_full().bg(rgb(ui::TEXT));
        let tool = (!fixed).then(|| {
            tool(&format!("hide-{}", page.name()), &hide, sign, window, cx)
                .absolute()
                .top(px(-6.))
                .right(px(-5.))
                .size(px(16.))
                .opacity(t)
                .on_click(cx.listener(move |this, _, window, cx| this.hide(page.name(), window, cx)))
                .into_any_element()
        });
        let cover = self.cover(page.name(), label, cx).inset_0().rounded(px(8.)).into_any_element();
        [Some(cover), tool].into_iter().flatten().collect()
    }

    /// What is hidden waits at the foot of the page.
    pub fn tray(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let t = self.arranging(window, cx);
        let words = &self.panel.as_ref().filter(|_| t > 0.)?.layout.text;
        let pages = self.layout.pages.iter().filter(|t| !t.shown).map(|t| (&t.id, &t.label));
        let blocks = self.layout.at(HIDDEN).map(|b| (&b.id, &b.label));
        let entries = pages.chain(blocks).map(|(id, label)| {
            let held = self.held().is_some_and(|h| h.id == *id);
            let come = motion::enter(key(SharedString::from(chip(id)), "come"), motion::CALM, window, cx);
            let entry =
                entry(label, Page::parse(id).is_some()).bg(rgb(ENTRY)).opacity(come).when(held, |s| s.invisible());
            let entry = div().relative().flex_none().max_w_full().child(entry).when(self.arrange.on && !held, |s| {
                s.child(self.cover(id, &format!("{}: {label}", words.show), cx).inset_0().rounded(px(8.)))
            });
            Settle::new(chip(id), "tray", &self.arrange.places, entry)
        });
        let entries = entries.collect::<Vec<_>>();
        let none = entries.is_empty();
        let over = self.held().is_some_and(|h| h.phase == Phase::Held && h.small && self.seen_in_tray(&h.id));
        let over = motion::ease(key("tray", "over"), if over { 1. } else { 0. }, motion::QUICK, window, cx);
        let armed = self.armed(Reset::Layout).is_some();
        let warning = motion::ease(key("restore", "armed"), if armed { 1. } else { 0. }, motion::QUICK, window, cx);
        let custom = self.layout.custom && self.arrange.on;
        let restore = animations::reset(self, Reset::Layout, &words.restore, custom, warning, window, cx);
        let entries = div()
            .id("hidden")
            .min_w_0()
            .max_h(px(ENTRY_HIGH * 2. + 6.))
            .overflow_y_scroll()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(entries)
            .when(none, |s| s.child(vacant(px(ENTRY_HIGH)).w(px(110.)).rounded(px(8.))));
        let title = ui::heading(&words.hidden).flex_none();
        // All in one line where there is room for it.
        let width = ui::content_width(window);
        let line = div().w(width).flex().gap(px(14.));
        let end = div().flex_none().h(px(ENTRY_HIGH)).flex().items_center().child(restore);
        let line = if width >= px(560.) {
            line.child(title.h(px(ENTRY_HIGH)).flex().items_center()).child(entries.flex_1()).child(end)
        } else {
            let head = div().flex().items_center().justify_between().gap(px(14.)).child(title).child(end);
            line.flex_col().gap(px(4.)).child(head).child(entries)
        };
        let content = div()
            .relative()
            .px(ui::PADDING)
            .py(px(12.))
            .flex()
            .flex_col()
            .items_center()
            .child(motion::place(&self.arrange.places, "tray-size"))
            .child(line);
        let high = self.arrange.places.borrow().get("tray-size").map_or(px(54.), |b| b.size.height);
        Some(
            div()
                .relative()
                .flex_none()
                .w_full()
                .bg(motion::mix(0x2b2b29, 0x3a322d, over))
                .border_t_1()
                .border_color(rgb(0x363530))
                .overflow_hidden()
                .when(t < 1., |s| s.h(high * t))
                .child(motion::place(&self.arrange.places, "tray"))
                .child(content),
        )
    }

    fn seen_in_tray(&self, id: &str) -> bool {
        self.layout.tab(id).map_or_else(|| self.layout.block(id).is_some_and(|b| b.place == HIDDEN), |t| !t.shown)
    }

    /// What is in the hand, above everything, and the ears of the whole window while it is.
    pub fn hand(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let ears = (self.arrange.on && self.arrange.hand.is_some()).then(|| ears(cx));
        let Some(hand) = self.held() else { return ears.map(IntoElement::into_any_element) };
        let held = hand.phase == Phase::Held;
        let block = self.layout.block(&hand.id);
        let label = block.map(|b| &b.label).or(self.layout.tab(&hand.id).map(|t| &t.label));
        let label = label.cloned().unwrap_or_default();
        let hidden = self.seen_in_tray(&hand.id);
        let first = !hand.drawn.replace(true);

        // What it is about to be, and the way there from what it is.
        let small = if first || held { hand.small } else { block.is_none() || hidden };
        let out = self.outset(&hand.id);
        let place = block.map_or("", |b| b.place.as_str());
        let wide = block.map_or(hand.from.size.width, |b| {
            if hidden { hand.from.size.width.max(LEAST) } else { width_of(b, self.room(place, window)) + out * 2. }
        });
        let name = match (hidden, block) {
            (true, _) => chip(&hand.id),
            (false, None) => tab(&hand.id),
            (false, Some(_)) => hand.id.clone(),
        };
        let (goal, content, word) = {
            let places = self.arrange.places.borrow();
            let goal = places.get(&*name).map(|b| if block.is_some() && !hidden { b.dilate(out) } else { *b });
            let fresh = |name: &str| places.get(name).filter(|_| !first).map(|b| b.size);
            (goal, fresh("hand").unwrap_or(hand.from.size), fresh("hand-word").map(|s| s.width + px(26.)))
        };
        let number = |channel: &'static str| key(("hand", hand.number), channel);
        let form = motion::glide(number("form"), if small { 100. } else { 0. }, window, cx) / 100.;
        let wide = if first && !small { hand.from.size.width } else { wide };
        let wide = px(motion::glide(number("wide"), wide.into(), window, cx));
        let entry_wide = match (block, held, goal) {
            (None, ..) => hand.from.size.width,
            (_, false, Some(goal)) if hidden => goal.size.width,
            _ => word.unwrap_or(px(120.)),
        };
        let entry_high = if block.is_none() && !hidden { hand.from.size.height } else { px(ENTRY_HIGH) };
        let mix = |a: Pixels, b: Pixels| a + (b - a) * form.clamp(0., 1.);
        let extent = size(mix(wide, entry_wide), mix(content.height, entry_high));
        let lift = motion::flip(number("lift"), held && !first, window, cx);
        let free = if held || first {
            hand.pointer - point(extent.width * hand.at.x, extent.height * hand.at.y)
        } else {
            goal.map_or(hand.pointer, |b| b.origin)
        };
        let x = motion::land(number("x"), free.x.into(), !held && !first, window, cx);
        let y = motion::land(number("y"), free.y.into(), !held && !first, window, cx);
        if !held {
            let lost = goal.is_none() && hand.lost.replace(hand.lost.get() + 1) > 8;
            let there = goal.is_some_and(|b| px(x) == b.origin.x && px(y) == b.origin.y)
                && lift == 0.
                && (form == 0. || form == 1.);
            let there = there && !first;
            let number = hand.number;
            if lost || there {
                cx.defer_in(window, move |this, _, cx| {
                    if this.arrange.hand.as_ref().is_some_and(|h| h.number == number) {
                        this.arrange.hand = None;
                        cx.notify();
                    }
                });
            } else {
                cx.on_next_frame(window, |_, _, cx| cx.notify());
            }
        }

        let base = if place == SIDE { FRAME_SIDE } else { FRAME };
        let part = (form < 1. && block.is_some()).then(|| {
            let part = motion::still(true, || self.part(&hand.id, wide - out * 2., window, cx));
            let part = part.unwrap_or_else(|| ui::heading(&label).min_h(px(24.)));
            div()
                .absolute()
                .top_0()
                .left_0()
                .w(wide)
                .p(out)
                .opacity((1. - form * 1.5).clamp(0., 1.))
                .child(motion::place(&self.arrange.places, "hand"))
                .child(part)
        });
        let word = (form > 0.).then(|| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .opacity((form * 2. - 0.6).clamp(0., 1.))
                .text_size(px(if block.is_none() { 14. } else { 13. }))
                .whitespace_nowrap()
                .child(div().relative().child(motion::place(&self.arrange.places, "hand-word")).child(label.clone()))
        });
        let shadow = |y: f32, blur: f32, dark: f32| BoxShadow {
            color: Hsla::black().opacity(dark * lift.clamp(0., 1.)),
            offset: point(px(0.), px(y)),
            blur_radius: px(blur),
            spread_radius: px(0.),
            inset: false,
        };
        let color = motion::mix(base, ENTRY, form);
        let color = motion::blend(color, LIFTED, lift.clamp(0., 1.));
        let thing = div()
            .absolute()
            .left(px(x))
            .top(px(y - 5. * lift))
            .w(extent.width)
            .h(extent.height)
            .rounded(mix(px(14.), px(8.)))
            .bg(color)
            .border_1()
            .border_color(motion::blend(rgb(RIM), 0x4a4945, lift.clamp(0., 1.)))
            .shadow(vec![shadow(14., 34., 0.4), shadow(3., 8., 0.3)])
            .child(div().size_full().overflow_hidden().children(part).children(word))
            // Nothing in it feels the pointer.
            .child(div().absolute().inset_0().block_mouse_except_scroll().cursor_grabbing());
        let whole = div().absolute().inset_0().child(thing).children(ears);
        Some(whole.into_any_element())
    }
}

/// Hears the pointer wherever it is: over what cannot be pressed and outside the window.
fn ears(cx: &mut Context<Busycrab>) -> impl IntoElement + use<> {
    let view = cx.entity();
    canvas(
        |_, _, _| {},
        move |_, (), window, _| {
            let moves = view.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase.capture() {
                    let down = event.pressed_button == Some(MouseButton::Left);
                    moves.update(cx, |this, cx| this.moved(event.position, down, window, cx));
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase.capture() && event.button == MouseButton::Left {
                    view.update(cx, |this, cx| {
                        this.moved(event.position, true, window, cx);
                        this.let_go(true, window, cx);
                    });
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

/// A quiet place where something can go.
fn vacant(high: Pixels) -> Div {
    div().h(high).rounded(px(14.)).border_1().border_dashed().border_color(rgba(0xffffff40)).bg(rgba(0xffffff06))
}

fn entry(label: &str, page: bool) -> Div {
    div()
        .relative()
        .h(px(ENTRY_HIGH))
        .px(px(13.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .child(div().min_w_0().truncate().child(label.to_owned()))
        // A page keeps the line of its tab.
        .when(page, |s| {
            s.child(
                div()
                    .absolute()
                    .left(px(13.))
                    .right(px(13.))
                    .bottom(px(4.))
                    .h(px(1.5))
                    .rounded_full()
                    .bg(rgb(ui::ACCENT)),
            )
        })
}

/// A small round button.
fn tool(id: &str, label: &str, sign: Div, window: &mut Window, cx: &mut Context<Busycrab>) -> Stateful<Div> {
    let (tool, hover) = ui::press(SharedString::from(id.to_owned()), Role::Button, window, cx);
    let label = SharedString::from(label.to_owned());
    let name = id.to_owned();
    tool.aria_label(label.clone())
        .debug_selector(|| name)
        .block_mouse_except_scroll()
        .size(px(20.))
        .rounded_full()
        .bg(motion::mix(0x55534d, 0x77746b, hover))
        .flex()
        .items_center()
        .justify_center()
        .child(sign)
        .when(!label.is_empty(), |s| s.tooltip(move |_, cx| cx.new(|_| Tip(label.clone())).into()))
}
