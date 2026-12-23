//! Tokens by day: the bar chart and the heatmap below it, which share one selected day. While a day is
//! selected the headline and the legend speak of that day instead of the range, so its numbers have
//! a fixed place and nothing ever lies over the bars. Days are counted back from today (0), as the
//! ranges are.
//!
//! A change of range moves two numbers, the count of days in view and the top of the axis. Bars,
//! grid and labels all follow from them, so the chart zooms from any state to any other.
use crate::model::{Daily, DailyDay, Part, Range, Stats};
use crate::motion::{self, key};
use crate::ui;
use gpui::{
    App, Bounds, ClickEvent, Context, Corners, Div, FocusHandle, Hsla, IntoElement, KeyDownEvent, MouseMoveEvent,
    Pixels, Point, Role, SharedString, Window, canvas, div, fill, point, prelude::*, px, rgb, rgba, size,
};
use std::cell::Cell;
use std::rc::Rc;

/// No activity, then the four shades of src/stats.ts.
pub const SHADES: [u32; 5] = [0x32312e, 0x5b3426, 0x95513a, 0xd97757, 0xffb296];
/// Most used model first. Chosen so that any two stay apart for colour-blind eyes as well: their
/// lightness differs, not only their hue.
const MODELS: [u32; 5] = [0xd97757, 0xf6dfcb, 0x9281e1, 0x52bfb9, 0x367794];

/// The bars leave this room for the axis values, which stand on the lines of the grid.
const AXIS: f32 = 64.;
/// The cells of the heatmap are flatter than wide, so it stays the quieter of the two.
const ROW: f32 = 21.;
/// In the column there are as many weeks as cells of this size have room for.
const CELL: f32 = 16.5;
/// The cells of days outside the chosen range are smaller, not paler: a shade means the same everywhere.
const OUTSIDE: f32 = 0.82;
/// A day with any tokens is at least this high.
const LEAST: f32 = 3.;

pub struct Chart {
    stats: Rc<Stats>,
    range: String,
    selected: Option<usize>,
    /// Chosen with a click or the keyboard: the pointer no longer moves it.
    pinned: bool,
    focus: FocusHandle,
    plot: Rc<Cell<Bounds<Pixels>>>,
    map: Rc<Cell<Bounds<Pixels>>>,
}

/// The visible part of the days while it moves.
#[derive(Clone, Copy)]
struct Zoom {
    count: f32,
    top: f32,
    /// Of the plot, in pixels.
    high: f32,
}

impl Zoom {
    fn slot(self, width: f32) -> f32 {
        width / self.count.max(1.)
    }

    /// The left edge of a day's slot.
    fn left(self, day: usize, width: f32) -> f32 {
        width - (day + 1) as f32 * self.slot(width)
    }

    fn day(self, x: f32, width: f32) -> Option<usize> {
        (x < width).then(|| ((width - x) / self.slot(width)) as usize)
    }

    fn height(self, tokens: f32) -> f32 {
        if tokens > 0. { (tokens / self.top.max(1.) * self.high).clamp(LEAST, self.high * 4.) } else { 0. }
    }
}

/// The space between two bars: none once the bars are hair thin.
fn gap(slot: f32) -> f32 {
    if slot < 2.5 { 0. } else { (slot * 0.26).clamp(0.6, 10.) }
}

/// How many days apart the dates under the chart are.
fn label_step(slot: f32) -> usize {
    [1, 2, 7, 14, 28, 56, 91, 182].into_iter().find(|days| *days as f32 * slot >= 76.).unwrap_or(364)
}

fn day(daily: &Daily, back: usize) -> Option<&DailyDay> {
    daily.days.len().checked_sub(back + 1).map(|i| &daily.days[i])
}

fn color(model: usize) -> u32 {
    MODELS[model.min(MODELS.len() - 1)]
}

impl Chart {
    pub fn new(cx: &mut App) -> Self {
        Self {
            stats: Rc::default(),
            range: "30".into(),
            selected: None,
            pinned: false,
            // The handle decides whether Tab stops here, not the element.
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            plot: Rc::default(),
            map: Rc::default(),
        }
    }

    pub fn show(&mut self, stats: Rc<Stats>, cx: &mut Context<Self>) {
        let today = |s: &Stats| s.daily.days.last().map(|d| d.date.clone());
        if today(&stats) != today(&self.stats) {
            // Days are counted from today, so another day has the place of the selected one.
            self.selected = None;
            self.pinned = false;
        }
        self.stats = stats;
        cx.notify();
    }

    /// For the next visit to the page.
    pub fn release(&mut self, cx: &mut Context<Self>) {
        if self.selected.is_some() {
            cx.notify();
        }
        self.selected = None;
        self.pinned = false;
    }

    /// The days in view and the axis, on their way.
    fn zoom(&self, range: &Range, high: f32, window: &mut Window, cx: &mut App) -> Zoom {
        Zoom {
            high,
            // An even zoom needs the logarithm.
            count: motion::ease(key("zoom", "count"), (range.count.max(1) as f32).ln(), motion::LONG, window, cx).exp(),
            top: motion::ease(key("zoom", "top"), range.top(), motion::LONG, window, cx),
        }
    }

    /// The headline, the bars and what their colours mean.
    pub fn bars(&self, width: Pixels, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let daily = &self.stats.daily;
        let range = self.range(daily)?;
        // As high as leaves room for the heatmap below it.
        let high = (f32::from(window.viewport_size().height) - 430.).clamp(170., 340.);
        let zoom = self.zoom(range, high, window, cx);
        let wave = motion::wave(key("bars", "wave"), window, cx);
        Some(
            div()
                .flex()
                .flex_col()
                .child(self.head(daily, range, width, window, cx))
                .child(self.plot(range, zoom, wave, width.into(), window, cx))
                .child(self.legend(range, window, cx)),
        )
    }

    /// `alone`: without the bars in sight it says itself which day is selected.
    pub fn calendar(&self, width: Pixels, alone: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let zoom = self.zoom(self.range(&self.stats.daily)?, 0., window, cx);
        let wave = motion::wave(key("map", "wave"), window, cx);
        Some(self.heatmap(zoom, wave, width.into(), alone, window, cx))
    }

    fn range<'a>(&self, daily: &'a Daily) -> Option<&'a Range> {
        daily.ranges.iter().find(|r| r.id == self.range).or(daily.ranges.first())
    }

    fn hover(&mut self, day: Option<usize>, cx: &mut Context<Self>) {
        if !self.pinned && self.selected != day {
            self.selected = day;
            cx.notify();
        }
    }

    /// A second click on the same day lets go of it.
    fn pin(&mut self, day: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.pinned = !(self.pinned && self.selected == Some(day));
        self.selected = Some(day);
        // The arrow keys go on from here.
        self.focus.focus(window, cx);
        // Widen the range until the day is in it.
        let daily = &self.stats.clone().daily;
        if self.range(daily).is_some_and(|r| r.count <= day)
            && let Some(range) = daily.ranges.iter().find(|r| r.count > day)
        {
            self.range = range.id.clone();
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let daily = &self.stats.daily;
        let count = self.range(daily).map_or(0, |r| r.count).min(daily.days.len());
        if count == 0 || event.keystroke.modifiers.modified() {
            return;
        }
        let from = self.selected.filter(|d| *d < count);
        let step = |days: isize| from.map_or(0, |d| d.saturating_add_signed(days).min(count - 1));
        let day = match event.keystroke.key.as_str() {
            "left" => step(1),
            "right" => step(-1),
            "up" => step(7),
            "down" => step(-7),
            "home" => count - 1,
            "end" => 0,
            "escape" => {
                self.pinned = false;
                self.selected = None;
                cx.notify();
                return;
            }
            _ => return,
        };
        self.selected = Some(day);
        self.pinned = true;
        cx.stop_propagation();
        cx.notify();
    }

    fn head(&self, daily: &Daily, range: &Range, width: Pixels, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let chosen = daily.ranges.iter().position(|r| r.id == range.id);
        let choice = ui::Choice::new("ranges", daily.ranges.len(), chosen, window, cx);
        let ranges = daily.ranges.iter().enumerate().map(|(i, r)| {
            let id = r.id.clone();
            ui::segment(&choice, i, SharedString::from(format!("range-{id}")), &r.label, window, cx).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.range = id.clone();
                    cx.notify();
                }),
            )
        });
        let ranges = ranges.collect::<Vec<_>>();
        let total = motion::number("total", &range.total, window, cx);
        // What the same usage would cost on the API: worth a look, but second to the tokens.
        let cost = (!range.cost.is_empty()).then(|| motion::number("total-cost", &range.cost, window, cx));
        let average = motion::number("daily-average", &range.average, window, cx);
        // Keeps its room when there is nothing to compare with, so the chart stays where it is.
        let change = {
            let text = if range.change.is_empty() { "+100%" } else { &range.change };
            div()
                .flex()
                .gap_x(px(6.))
                .when(range.change.is_empty(), |s| s.invisible())
                .child(div().text_color(rgb(if range.rising { ui::GREEN } else { ui::LINK })).child(text.to_owned()))
                .child(div().text_color(rgb(ui::MUTED)).child(daily.labels.change.clone()))
        };
        let dashes = div().flex().gap(px(2.)).children((0..3).map(|_| div().w(px(4.)).h(px(1.5)).bg(rgb(ui::TEXT))));
        let whole = headline(total, cost, &daily.labels.cost);
        let whole_facts = facts()
            .child(
                fact(&daily.labels.average, average).child(dashes.when(range.average_tokens <= 0., |s| s.invisible())),
            )
            .child(fact(&daily.labels.active, still(&range.active)))
            .child(change);

        // The selected day, or the last one while it leaves.
        let t =
            motion::ease(key("head", "day"), if self.selected.is_some() { 1. } else { 0. }, motion::CALM, window, cx);
        let (range_on, day_on) = motion::swap(t);
        let last = window.use_keyed_state("head-day", cx, |_, _| 0_usize);
        if let Some(day) = self.selected {
            last.update(cx, |last, _| *last = day);
        }
        let known = |text: &str| !matches!(text, "" | "–");
        let one = day(daily, *last.read(cx)).filter(|_| day_on > 0.);
        let (one, one_facts) = one
            .map(|day| {
                let cost = known(&day.cost).then(|| still(&day.cost));
                let facts = facts()
                    .child(ui::strong(&day.date))
                    .children(known(&day.time).then(|| fact(&daily.labels.time, still(&day.time))))
                    .children(known(&day.lines).then(|| fact(&daily.labels.lines, still(&day.lines))));
                (headline(still(&day.text), cost, &daily.labels.cost), facts)
            })
            .unzip();
        // The range and the day in one place; the range keeps its room.
        let both = |range: Div, day: Option<Div>| {
            div()
                .relative()
                .child(range.relative().top(px(-5. * (1. - range_on))).opacity(range_on))
                .children(day.map(|day| day.absolute().inset_0().top(px(5. * (1. - day_on))).opacity(day_on)))
        };
        let ranges = choice.group(ui::segments("ranges", &daily.title), 1, ui::CHOSEN, ui::CLEAR).children(ranges);
        // Beside each other where both fit, or the ranges first.
        let wide = width >= px(560.);
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .map(|s| if wide { s.flex_row_reverse().items_start() } else { s.flex_col().gap(px(10.)) })
                    .gap_x(px(12.))
                    .child(div().flex_none().flex().when(wide, |s| s.pt(px(6.))).child(ranges))
                    .child(both(whole, one).min_w_0().when(wide, |s| s.flex_1())),
            )
            .child(both(whole_facts, one_facts))
    }

    fn plot(
        &self,
        range: &Range,
        zoom: Zoom,
        wave: f32,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let daily = &self.stats.daily;
        let inner = (width - AXIS).max(1.);
        let count = range.count.min(daily.days.len());
        let shown = self.selected.filter(|d| *d < count);
        let (slot, high) = (zoom.slot(inner), zoom.high);
        // The band and its date keep their last place while they fade out.
        let last = window.use_keyed_state("last-day", cx, |_, _| 0_usize);
        if let Some(day) = self.selected {
            last.update(cx, |last, _| *last = day);
        }
        let last = *last.read(cx);
        let focus = motion::ease(key("band", "on"), if shown.is_some() { 1. } else { 0. }, motion::QUICK, window, cx);
        // Appear at the day, then glide from day to day.
        let place = |day: usize| zoom.left(day.min(count.saturating_sub(1)), inner);
        let band = if focus == 0. && shown.is_none() {
            place(last)
        } else {
            motion::chase(key("band", "x"), place(last), window, cx)
        };
        let pinned = motion::ease(key("band", "pinned"), if self.pinned { 1. } else { 0. }, motion::QUICK, window, cx);
        let average = motion::ease(key("average", "y"), range.average_tokens, motion::LONG, window, cx);

        let bars = {
            let (stats, plot, ticks) = (self.stats.clone(), self.plot.clone(), ticks_of(range));
            canvas(
                move |bounds, _, _| plot.set(bounds),
                // One layer: hundreds of parts that lie beside each other need no order among themselves,
                // and they are painted again with every frame of the moving picture.
                move |bounds, (), window, _| {
                    window.paint_layer(|window| {
                        let at = |x: f32, y: f32| point(bounds.left() + px(x), bounds.bottom() - px(y));
                        let area = |x: f32, y: f32, w: f32, h: f32| Bounds::new(at(x, y + h), size(px(w), px(h)));
                        for tick in &ticks {
                            let y = zoom.height(tick.tokens);
                            if y <= high + 1. {
                                window.paint_quad(fill(area(0., y, width, 1.), rgba(0xffffff12)));
                            }
                        }
                        if focus > 0. {
                            // Among hair-thin bars the band is what shows the day.
                            let wide = slot.max(5.);
                            let color = Hsla::white().opacity(if slot < 5. { 0.22 } else { 0.08 } * focus);
                            let band = area(band + (slot - wide) / 2., 0., wide, high);
                            window.paint_quad(fill(band, color).corner_radii(px((wide / 2.).min(6.))));
                        }
                        let side = gap(slot) / 2.;
                        let daily = &stats.daily;
                        let visible = (zoom.count.ceil() as usize + 1).min(daily.days.len());
                        for back in 0..visible {
                            let Some(day) = day(daily, back) else { continue };
                            let rise = motion::stagger(wave, 1. - back as f32 / zoom.count.max(1.));
                            let full = zoom.height(day.tokens) * rise;
                            let x = zoom.left(back, inner);
                            if full <= 0. || x + slot <= 0. {
                                continue;
                            }
                            let (left, wide) = ((x + side).max(0.), (slot - side * 2.).min(x + slot - side));
                            // The light goes with the band: a bar is as bright as the band covers it.
                            let under = (1. - (x - band).abs() / slot.max(1.)).clamp(0., 1.);
                            let fade = 1. - 0.2 * focus * (1. - under);
                            let radius = px((wide / 3.).min(4.));
                            let top = day.parts().last().map(|(model, _)| model);
                            // A hairline between the models, where there is room for one.
                            let line = if wide > 5. { 1. } else { 0. };
                            let mut below = 0.;
                            for (model, share) in day.parts() {
                                let part = full * share;
                                let high = if Some(model) == top || part < 3. { part } else { part - line };
                                let corners = if Some(model) == top {
                                    Corners {
                                        top_left: radius.min(px(high)),
                                        top_right: radius.min(px(high)),
                                        ..Default::default()
                                    }
                                } else {
                                    Corners::default()
                                };
                                let color = Hsla::from(rgb(color(model))).opacity(fade);
                                window.paint_quad(fill(area(left, below, wide, high), color).corner_radii(corners));
                                below += part;
                            }
                        }
                        let y = zoom.height(average);
                        let reach = inner * motion::stagger(wave, 1.);
                        let color = Hsla::from(rgb(ui::TEXT)).opacity(0.75);
                        let mut x = 0.;
                        while average > 0. && x < reach {
                            window.paint_quad(fill(area(x, y, 4_f32.min(reach - x), 1.), color));
                            x += 8.;
                        }
                    })
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .w(px(width))
            .h(px(high))
        };

        let values = ticks_of(range).into_iter().map(|tick| {
            let y = tick.tokens / zoom.top.max(1.) * high;
            // Values leave through the top while the axis shrinks.
            let over = (1. - (y - high) / 24.).clamp(0., 1.);
            let on =
                motion::enter(key(SharedString::from(format!("tick-{}", tick.text)), "on"), motion::CALM, window, cx);
            ui::note(&tick.text).absolute().right_0().top(px(high - y - 19.)).whitespace_nowrap().opacity(on * over)
        });
        let values = values.collect::<Vec<_>>();
        let mark = band + slot / 2.;
        let step = label_step(inner / count.max(1) as f32);
        let dates = (0..count).step_by(step).filter_map(|back| {
            let middle = zoom.left(back, inner) + slot / 2.;
            // A date near an edge would be cut or stick out.
            if !(26. ..=inner - 20.).contains(&middle) && !(back == 0 && slot < 52.) {
                return None;
            }
            let text = &day(daily, back)?.short;
            let on = motion::enter(key(SharedString::from(format!("date-{text}")), "on"), motion::CALM, window, cx);
            // While the days are still packed closer than their dates are wide.
            let on = on * ((step as f32 * slot - 48.) / 20.).clamp(0., 1.);
            // Makes way for the date of the selected day.
            let on = on * (1. - focus * (1. - ((middle - mark).abs() - 40.) / 20.).clamp(0., 1.));
            let place = div().absolute().top(px(high + 7.)).w(px(80.)).opacity(on).flex();
            let place = if back == 0 && middle > inner - 20. {
                place.left(px(inner - 80.)).justify_end()
            } else {
                place.left(px(middle - 40.)).justify_center()
            };
            Some(place.child(ui::note(text).whitespace_nowrap()))
        });
        let dates = dates.collect::<Vec<_>>();

        let date = day(daily, last).filter(|_| focus > 0.).map(|day| {
            div()
                .absolute()
                .top(px(high + 6.))
                .left(px(mark.clamp(26., inner - 20.) - 50.))
                .w(px(100.))
                .flex()
                .justify_center()
                .opacity(focus)
                .child(
                    ui::note(&day.short)
                        .px(px(7.))
                        .rounded(px(6.))
                        .whitespace_nowrap()
                        .text_color(rgb(ui::TEXT))
                        .bg(motion::mix(0x454440, ui::CHOSEN, pinned)),
                )
        });
        let chosen = self.selected.and_then(|d| day(daily, d));

        div()
            .id("plot")
            .role(Role::Slider)
            .aria_label(daily.title.clone())
            .aria_value(chosen.map(|d| format!("{}: {}", d.date, d.text)).unwrap_or_default())
            .track_focus(&self.focus.clone().tab_stop(!motion::is_still()))
            // The ring stands off, clear of the values and dates.
            .h(px(high + 41.))
            .p(px(9.))
            .pb(px(2.))
            .m(px(-10.))
            .mb(px(-3.))
            .mt(px(8.))
            .rounded(px(12.))
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(|s| s.border_color(rgb(ui::LINK)))
            .cursor_pointer()
            .on_key_down(cx.listener(|this, event, _, cx| this.key(event, cx)))
            .on_mouse_move({
                let bounds = self.plot.clone();
                cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                    let day = within(event.position, bounds.get())
                        .and_then(|(x, _)| zoom.day(x, inner))
                        .filter(|d| *d < count);
                    this.hover(day, cx);
                })
            })
            .on_hover(cx.listener(|this, on: &bool, _, cx| {
                if !on {
                    this.hover(None, cx);
                }
            }))
            .on_click({
                let bounds = self.plot.clone();
                cx.listener(move |this, event: &ClickEvent, window, cx| {
                    let place = within(event.position(), bounds.get());
                    if let Some(day) = place.and_then(|(x, _)| zoom.day(x, inner)).filter(|d| *d < count) {
                        this.pin(day, window, cx);
                    }
                })
            })
            .child(
                div()
                    .relative()
                    .size_full()
                    .child(bars)
                    .children(values)
                    .children(dates)
                    .children(date)
                    .child(ui::reach(self.focus.clone())),
            )
    }

    fn heatmap(
        &self,
        zoom: Zoom,
        wave: f32,
        width: f32,
        alone: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let Stats { daily, days, .. } = &*self.stats;
        let all = days.cells.len().div_ceil(7).max(1);
        let weeks = if width < 400. { all.min(((width + 5.) / CELL) as usize).max(1) } else { all };
        // Of the older ones.
        let skipped = (all - weeks) * 7;
        // The last column has no gap behind it.
        let step = (width + 5.) / weeks as f32;
        let row = step.min(if weeks < all { step } else { ROW });
        let gap = (step * 0.21).clamp(3., 5.);
        let between = gap.min(4.);
        let total = days.cells.len().saturating_sub(skipped);
        let place = move |back: usize| {
            let i = total.saturating_sub(back + 1);
            ((i / 7) as f32 * step, (i % 7) as f32 * row)
        };
        let chosen = self.selected.filter(|d| *d < total);
        let last = window.use_keyed_state("last-cell", cx, |_, _| 0_usize);
        if let Some(day) = chosen {
            last.update(cx, |last, _| *last = day);
        }
        let on = motion::ease(key("cell", "on"), if chosen.is_some() { 1. } else { 0. }, motion::QUICK, window, cx);
        let (x, y) = place((*last.read(cx)).min(total.saturating_sub(1)));
        let ring = if on == 0. && chosen.is_none() {
            (x, y)
        } else {
            (motion::chase(key("cell", "x"), x, window, cx), motion::chase(key("cell", "y"), y, window, cx))
        };
        let cells = {
            let (stats, map) = (self.stats.clone(), self.map.clone());
            canvas(
                move |bounds, _, _| map.set(bounds),
                move |bounds, (), window, _| {
                    window.paint_layer(|window| {
                        // Whole pixels, so every cell has the same crisp edges.
                        let scale = window.scale_factor();
                        let snap = |v: f32| (v * scale).round() / scale;
                        let (wide, high) = (snap(step - gap), snap(row - between));
                        // A cell or its frame: `part` of the full size, `more` pixels larger.
                        let square = |(x, y): (f32, f32), part: f32, more: f32, color: Hsla, window: &mut Window| {
                            let middle = point(px(snap(x) + wide / 2.), px(snap(y) + high / 2.));
                            let size = size(px(wide * part + more), px(high * part + more));
                            let place = Bounds::centered_at(bounds.origin + middle, size);
                            window.paint_quad(fill(place, color).corner_radii(px(4. * part + more / 2.)));
                        };
                        let shade = |i: usize| Hsla::from(rgb(SHADES[stats.days.cells[skipped + i].shade.min(4)]));
                        for i in 0..total {
                            let t = motion::stagger(wave, (i / 7 + i % 7) as f32 / (weeks as f32 + 6.));
                            // The days of the chosen range are full, the others small.
                            let inside = (zoom.count - (total - 1 - i) as f32).clamp(0., 1.);
                            square(place(total - 1 - i), t * (OUTSIDE + (1. - OUTSIDE) * inside), 0., shade(i), window);
                        }
                        if on > 0. {
                            // A light frame with a dark edge to both sides, over the cells around it.
                            for (more, color) in [(12., ui::BACK), (8., ui::TEXT), (4., ui::BACK)] {
                                let color = Hsla::from(rgb(color)).opacity(on);
                                square(ring, 1., more - 6. * (1. - on), color, window);
                            }
                            let under = (ring.0 / step).round() as usize * 7 + (ring.1 / row).round() as usize;
                            square(ring, 1., 0., shade(under.min(total.saturating_sub(1))), window);
                        }
                    })
                },
            )
            .w(px(weeks as f32 * step))
            .h(px(7. * row))
        };
        let back_at = {
            let bounds = self.map.clone();
            move |position: Point<Pixels>| {
                let (x, y) = within(position, bounds.get())?;
                let i = (x / step) as usize * 7 + ((y / row) as usize).min(6);
                (i < total).then(|| total - 1 - i)
            }
        };
        let known = daily.days.len();
        let map = div()
            .id("map")
            .flex_none()
            .cursor_pointer()
            .on_mouse_move({
                let back_at = back_at.clone();
                cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                    this.hover(back_at(event.position).filter(|d| *d < known), cx)
                })
            })
            .on_hover(cx.listener(|this, on: &bool, _, cx| {
                if !on {
                    this.hover(None, cx);
                }
            }))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if let Some(day) = back_at(event.position()).filter(|d| *d < known) {
                    this.pin(day, window, cx);
                }
            }))
            .child(cells);
        let months = days
            .months
            .iter()
            .filter_map(|m| Some((&m.label, m.column.checked_sub(skipped / 7).filter(|c| *c < weeks)?)))
            .map(|(label, column)| ui::note(label).absolute().left(px(column as f32 * step)).whitespace_nowrap());
        let (months_on, day_on) = motion::swap(if alone { on } else { 0. });
        let one = day(daily, *last.read(cx)).filter(|_| day_on > 0.).map(|day| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .justify_between()
                .gap(px(12.))
                .opacity(day_on)
                .child(ui::note(&day.date).truncate())
                .child(ui::note(&day.text).whitespace_nowrap().text_color(rgb(ui::TEXT)))
        });
        div().child(map).child(
            div()
                .relative()
                .mt(px(3.))
                .h(px(18.))
                .child(div().absolute().inset_0().opacity(months_on).children(months))
                .children(one),
        )
    }

    /// All time, in the colours of the bars.
    pub fn models(&self, width: Pixels, window: &mut Window, cx: &mut App) -> Option<Div> {
        let Stats { daily, models, .. } = &*self.stats;
        if models.rows.is_empty() {
            return None;
        }
        let (name, value) = if width < px(280.) { (px(76.), px(74.)) } else { (px(108.), px(AXIS + 18.)) };
        let rows = models.rows.iter().map(|m| {
            let share = motion::grow(SharedString::from(format!("share-{}", m.name)), m.share, window, cx);
            let color = color(daily.models.iter().position(|name| *name == m.name).unwrap_or(MODELS.len()));
            div()
                .flex()
                .items_center()
                .gap(px(14.))
                .child(div().flex_none().w(name).truncate().child(m.name.clone()))
                .child(div().flex_1().min_w_0().child(ui::bar(share, px(6.), color)))
                .child(
                    ui::numbers(m.text.clone())
                        .flex_none()
                        .w(value)
                        .text_right()
                        .whitespace_nowrap()
                        .text_color(rgb(ui::SOFT)),
                )
        });
        let rows = rows.collect::<Vec<_>>();
        Some(div().flex().flex_col().gap(px(9.)).child(ui::strong(&models.title).mb(px(3.))).children(rows))
    }

    /// The names of the colours, each with its part of the range or of the selected day. The second
    /// line always has its room, so nothing below moves.
    fn legend(&self, range: &Range, window: &mut Window, cx: &mut App) -> Div {
        let daily = &self.stats.daily;
        let t = motion::ease(
            key("legend", "day"),
            if self.selected.is_some() { 1. } else { 0. },
            motion::QUICK,
            window,
            cx,
        );
        let split = self.selected.and_then(|d| day(daily, d)).map_or(&range.split, |d| &d.split);
        let entries = daily.models.iter().enumerate().map(|(i, name)| {
            let part = split.get(i).filter(|p| p.tokens > 0.);
            let used = if part.is_some() { 1. } else { 0. };
            let used = motion::ease(key(("legend", i), "used"), used, motion::QUICK, window, cx);
            let text = part.map(|p| p.text.as_str()).unwrap_or_default();
            let value = motion::number(&format!("legend-{i}"), text, window, cx);
            // Keeps the room of the longest value, so the names stay where they are.
            let days = daily.days.iter().rev().take(range.count);
            let texts = days.map(|d| &d.split).chain([&range.split]).filter_map(|s| Some(&s.get(i)?.text));
            let longest = texts.max_by_key(|t| t.chars().count()).cloned().unwrap_or_default();
            div()
                .opacity(1. - 0.5 * t * (1. - used))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .line_height(px(18.))
                .whitespace_nowrap()
                .child(div().flex_none().size(px(9.)).rounded(px(2.5)).bg(rgb(color(i))))
                .child(div().text_color(rgb(ui::MUTED)).child(name.clone()))
                .child(
                    div()
                        .relative()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(ui::numbers(longest).invisible())
                        .child(ui::counting(value).absolute().top_0().left_0()),
                )
        });
        let entries = entries.collect::<Vec<_>>();
        div().mt(px(8.)).flex().flex_wrap().gap_x(px(18.)).gap_y(px(4.)).children(entries)
    }
}

/// The position inside the bounds, if it is inside.
fn within(position: Point<Pixels>, bounds: Bounds<Pixels>) -> Option<(f32, f32)> {
    let p = position - bounds.origin;
    bounds.contains(&position).then(|| (f32::from(p.x), f32::from(p.y)))
}

/// The large number and what it cost.
fn headline(tokens: (String, f32), cost: Option<(String, f32)>, cost_label: &str) -> Div {
    let cost = cost.map(|cost| {
        div()
            .flex()
            .items_baseline()
            // Its letters stand on the line of the large ones.
            .relative()
            .top(px(-3.5))
            .min_w_0()
            .gap(px(6.))
            .child(ui::counting(cost).flex_none().font_weight(gpui::FontWeight::SEMIBOLD))
            .child(div().min_w_0().truncate().text_color(rgb(ui::MUTED)).child(cost_label.to_owned()))
    });
    div()
        .flex()
        .items_baseline()
        .gap_x(px(12.))
        .whitespace_nowrap()
        .child(
            ui::counting(tokens)
                .text_size(px(36.))
                .line_height(px(46.))
                .flex_none()
                .font_weight(gpui::FontWeight::SEMIBOLD),
        )
        .children(cost)
}

/// The lines of the scale. With no tokens at all there is only the ground: a scale up to "1" says nothing.
fn ticks_of(range: &Range) -> Vec<Part> {
    range.ticks.iter().filter(|t| t.tokens <= 0. || range.average_tokens > 0.).cloned().collect()
}

/// A text that does not count.
fn still(text: &str) -> (String, f32) {
    (text.to_owned(), 1.)
}

fn facts() -> Div {
    div().flex().flex_wrap().gap_x(px(18.))
}

fn fact(label: &str, value: (String, f32)) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(div().text_color(rgb(ui::MUTED)).child(label.to_owned()))
        .child(ui::counting(value).font_weight(gpui::FontWeight::SEMIBOLD))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Page;
    use crate::tests::App as Test;
    use gpui::{Modifiers, TestAppContext};

    #[gpui::test]
    fn the_arrow_keys_walk_through_the_days(cx: &mut TestAppContext) {
        let app = Test::open(Page::Stats, cx);
        let chart = app.view.read_with(app.cx, |v, _| v.chart.clone());
        app.cx.update(|window, cx| chart.read(cx).focus.clone().focus(window, cx));
        for (keys, day) in [
            ("left", 0),
            ("left left", 2),
            ("right", 1),
            ("up", 8),
            ("down down", 0),
            ("right", 0),
            ("home", 29),
            ("left", 29),
            ("end", 0),
        ] {
            app.cx.simulate_keystrokes(keys);
            chart.read_with(app.cx, |c, _| assert_eq!((c.selected, c.pinned), (Some(day), true), "{keys}"));
        }
        app.cx.simulate_keystrokes("escape");
        chart.read_with(app.cx, |c, _| assert_eq!((c.selected, c.pinned), (None, false)));
    }

    #[gpui::test]
    fn tab_goes_from_the_ranges_to_the_chart(cx: &mut TestAppContext) {
        let app = Test::open(Page::Stats, cx);
        let focus = app.view.read_with(app.cx, |v, cx| v.chart.read(cx).focus.clone());
        for keys in ["tab tab tab", "shift-tab left tab"] {
            app.cx.simulate_keystrokes(keys);
            assert!(app.cx.update(|window, _| focus.is_focused(window)), "{keys}");
        }
    }

    #[gpui::test]
    fn the_pointer_shows_a_day_and_a_click_pins_it(cx: &mut TestAppContext) {
        let mut app = Test::open(Page::Stats, cx);
        app.rest();
        let chart = app.view.read_with(app.cx, |v, _| v.chart.clone());
        let (plot, map) = chart.read_with(app.cx, |c, _| (c.plot.get(), c.map.get()));
        // The middle of a day in the 30 day range.
        let inner = plot.size.width - px(AXIS);
        let bar = |day: usize| point(plot.left() + inner * (1. - (day as f32 + 0.5) / 30.), plot.center().y);
        let state = |app: &mut Test| chart.read_with(app.cx, |c, _| (c.selected, c.pinned));

        app.cx.simulate_mouse_move(bar(4), None, Modifiers::none());
        assert_eq!(state(&mut app), (Some(4), false));
        app.cx.simulate_mouse_move(point(plot.right() - px(9.), plot.center().y), None, Modifiers::none());
        assert_eq!(state(&mut app), (None, false), "the axis values belong to no day");
        app.cx.simulate_click(bar(4), Modifiers::none());
        app.cx.simulate_mouse_move(bar(9), None, Modifiers::none());
        assert_eq!(state(&mut app), (Some(4), true), "a pinned day stays");
        app.cx.simulate_keystrokes("left");
        assert_eq!(state(&mut app), (Some(5), true), "the keys go on from the click");
        app.cx.simulate_click(bar(5), Modifiers::none());
        app.cx.simulate_mouse_move(bar(9), None, Modifiers::none());
        assert_eq!(state(&mut app), (Some(9), false), "a second click lets go");

        // In the column the first cell is 139 days back, so the chart has to show more days.
        app.cx.simulate_click(map.origin + point(px(4.), px(4.)), Modifiers::none());
        assert_eq!(state(&mut app), (Some(139), true));
        chart.read_with(app.cx, |c, _| assert_eq!(c.range, "all"));
    }

    #[test]
    fn every_pixel_of_the_chart_belongs_to_one_day() {
        for count in [7, 30, 90, 170, 900] {
            let zoom = Zoom { count: count as f32, top: 1., high: 230. };
            for day in 0..count {
                let middle = zoom.left(day, 670.) + zoom.slot(670.) / 2.;
                assert_eq!(zoom.day(middle, 670.), Some(day), "{count} days");
            }
            assert_eq!(zoom.day(669.99, 670.), Some(0), "today is at the right edge");
        }
    }

    #[test]
    fn an_empty_range_has_no_scale() {
        let part = |tokens| Part { tokens, ..Default::default() };
        let range = |average_tokens| Range { average_tokens, ticks: vec![part(0.), part(1.)], ..Default::default() };
        assert_eq!(ticks_of(&range(0.)).len(), 1);
        assert_eq!(ticks_of(&range(0.5)).len(), 2);
    }

    #[test]
    fn small_days_stay_visible_and_empty_ones_do_not() {
        let zoom = Zoom { count: 30., top: 2e9, high: 230. };
        assert_eq!(zoom.height(0.), 0.);
        assert_eq!(zoom.height(1.), LEAST);
        assert_eq!(zoom.height(2e9), 230.);
    }

    #[test]
    fn dates_never_touch() {
        for count in [7, 30, 90, 170, 400, 2000] {
            let slot = 670. / count as f32;
            assert!(label_step(slot) as f32 * slot >= 60., "{count} days");
        }
    }
}
