//! The column on the left: the card as friends see it, the numbers of the last day, the rank, and
//! whether the card is shown. It is on every page and never moves with them.
use crate::layout::SIDE;
use crate::model::{Panel, Rank, Tile};
use crate::motion::{self, key};
use crate::replica::Card;
use crate::ui;
use crate::view::{Busycrab, art_path};
use gpui::{AnyElement, Bounds, Context, Div, FontWeight, SharedString, Window, canvas, div, img, prelude::*, px, rgb};
use gpui_component::scroll::Scrollbar;

pub const PADDING: f32 = 16.;
/// The large picture, as a part of the column. Beside text of this size Discord's is as large.
const PICTURE: f32 = 0.29;

pub fn render(view: &Busycrab, window: &mut Window, cx: &mut Context<Busycrab>) -> AnyElement {
    let low = window.viewport_size().height < px(600.);
    let end = px(if low { 14. } else { PADDING });
    let column = div().size_full().bg(rgb(ui::SIDE)).px(px(PADDING)).pt(end);
    let Some(panel) = &view.panel else { return column.into_any_element() };
    // The column comes once, with the first state.json.
    let t = motion::enter(key("side", "enter"), motion::CALM, window, cx);
    let mut blocks = view.stand(SIDE, window, cx);
    // The switch at the top stays there, whatever is scrolled below it.
    let first = view.layout.at(SIDE).next().is_some_and(|b| b.id == "status");
    let first = (first && !blocks.is_empty()).then(|| blocks.remove(0));
    let places = view.arrange.places.clone();
    // Where the blocks would be without scrolling, so they glide only when they really move.
    let ground = canvas(
        move |bounds, _, _| {
            let mut places = places.borrow_mut();
            let at = |name: &str| places.get(name).copied().unwrap_or_default();
            let (column, view) = (at("column"), at("column-view"));
            places.insert(SIDE.into(), Bounds::new(column.origin + bounds.origin - view.origin, bounds.size));
        },
        |_, (), _, _| {},
    );
    // What has scrolled up ends at a hairline.
    let edge = (-f32::from(view.column_scroll.offset().y) / 16.).clamp(0., 1.);
    let scrolled =
        div().id("column").size_full().px(px(PADDING)).track_scroll(&view.column_scroll).overflow_y_scroll().child(
            div().relative().min_h_full().pb(end).flex().flex_col().child(ground.absolute().inset_0()).children(blocks),
        );
    column
        .relative()
        .flex()
        .flex_col()
        .child(motion::place(&view.arrange.places, "column"))
        .child(motion::place(&view.arrange.places, SIDE))
        .child(card(view, panel, t, window, cx))
        .children(first.map(|first| div().flex_none().opacity(t).child(first)))
        .child(ui::unmoved())
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .mx(px(-PADDING))
                .opacity(t)
                .child(motion::place(&view.arrange.places, "column-view"))
                .child(scrolled)
                .child(view.follow_keys(&view.column_scroll))
                .child(div().absolute().top_0().w_full().h(px(1.)).bg(rgb(0x363530)).opacity(edge))
                .child(div().absolute().inset_0().child(Scrollbar::vertical(&view.column_scroll))),
        )
        .into_any_element()
}

fn card(view: &Busycrab, panel: &Panel, enter: f32, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let discord = &panel.discord;
    let dim = motion::ease(key("side", "dim"), if view.live() { 0. } else { 1. }, motion::CALM, window, cx);
    Card {
        name: "side",
        screens: &view.screens[0],
        film: &view.film,
        heading: &discord.heading,
        title: view.card_title(panel, cx),
        details: &discord.details,
        line: &discord.state,
        typed: false,
        toward: 0.,
        pull: 0.,
        fresh: 0.,
        hover: &discord.hover,
        badge: &discord.badge,
        badge_hover: &discord.badge_hover,
        // A new scene fades in, in step with its picture.
        scene: format!("{}{}", discord.details, panel.art).into(),
        way: 0.,
        picture: ui::side_width(window) * PICTURE,
        enter,
        dim,
        note: "",
        height: px(0.),
        flight: None,
        start: (view.live() && panel.start > 0).then_some(panel.start),
    }
    .draw(window, cx)
}

pub fn numbers(stats: &[Tile], window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let numbers = stats.iter().enumerate().map(|(i, tile)| {
        let value = motion::number(&format!("side-{i}"), &tile.value, window, cx);
        div()
            .min_w_0()
            .child(
                ui::counting(value)
                    .text_size(px(16.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_nowrap(),
            )
            .child(ui::heading(&tile.label).line_height(px(17.)).truncate())
    });
    let numbers = numbers.collect::<Vec<_>>();
    div().flex_none().flex().justify_between().gap(px(8.)).children(numbers)
}

pub fn badge(rank: &Rank, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let low = window.viewport_size().height < px(600.);
    let t = motion::enter(key("rank", "enter"), motion::CALM, window, cx);
    div()
        .flex_none()
        .opacity(t)
        .flex()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .flex_none()
                .size(px(if low { 36. } else { 44. }))
                .children(art_path(&format!("rank-{}.png", rank.level)).map(|path| img(path).size_full())),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(ui::strong(&rank.name).line_height(px(18.)).truncate())
                .child(ui::heading(&rank.text).line_height(px(17.)).mb(px(4.)).line_clamp(2).text_ellipsis())
                .child(ui::bar(motion::grow("rank", rank.progress, window, cx), px(4.), ui::ACCENT)),
        )
}

/// The status with the switch, and below it the note with the one-hour break.
pub fn visibility(view: &Busycrab, panel: &Panel, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let color = match panel.state.as_str() {
        "live" if view.current() => ui::GREEN,
        "waiting" => ui::YELLOW,
        _ => ui::GREY,
    };
    let dot = motion::tint("dot", color, window, cx);
    let on = motion::enter(key(SharedString::from(panel.status.clone()), "status"), motion::CALM, window, cx);
    let (status, note) = if view.current() { (&*panel.status, &*panel.note) } else { ("", "") };
    let show = ui::switch("show", &panel.show.label, panel.show.checked, window, cx);
    let press = |id: &str| {
        let id = id.to_owned();
        cx.listener(move |this, _, _, cx| this.press(&id, cx))
    };
    let (press_show, press_snooze) = (press(&panel.show.id), press(&panel.snooze.id));
    // A card that is hidden for good has nothing to hide for an hour.
    let snooze = (panel.show.checked || panel.snooze.checked).then(|| {
        ui::button("snooze", &panel.snooze.label, ui::CLEAR, window, cx)
            .min_h(px(22.))
            .mx(px(-8.))
            .px(px(7.))
            .py(px(1.))
            .rounded(px(6.))
            .text_size(px(12.))
            .text_color(rgb(ui::SOFT))
            .on_click(press_snooze)
    });
    div()
        .flex_none()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(9.))
                .child(div().flex_none().size(px(8.)).rounded_full().bg(dot))
                .child(div().flex_1().min_w_0().text_size(px(13.5)).opacity(on).child(status.to_owned()))
                .child(show.debug_selector(|| "show".into()).flex_none().mr(px(-6.)).on_click(press_show)),
        )
        .child(
            div()
                .min_h(px(22.))
                .pl(px(17.))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_x(px(16.))
                .child(ui::heading(note).opacity(on))
                .children(snooze),
        )
}
