use crate::model::{Check, Panel, Toggle};
use crate::motion::{self, key};
use crate::ui;
use crate::view::Busycrab;
use gpui::{Context, Div, Pixels, Role, SharedString, Stateful, Window, div, prelude::*, px, rgb, rgba};

pub fn switches(panel: &Panel, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let switches = panel.switches.iter().map(|toggle| {
        let id = toggle.id.clone();
        ui::switch_row(SharedString::from(id.clone()), &toggle.label, toggle.checked, window, cx)
            .on_click(cx.listener(move |this, _, _, cx| this.press(&id, cx)))
    });
    let switches = switches.collect::<Vec<_>>();
    div().flex().flex_col().child(ui::heading(&panel.text.general).mb(px(4.))).children(switches)
}

pub fn language(view: &Busycrab, panel: &Panel, width: Pixels, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(16.))
                .child(ui::heading(&panel.languages.title))
                .child(whose(view, panel, window, cx)),
        )
        .child(languages(view, panel, width, window, cx))
}

/// The card and this window each have a language; the switch between them is the popup's.
fn whose(view: &Busycrab, panel: &Panel, window: &mut Window, cx: &mut Context<Busycrab>) -> Stateful<Div> {
    let choice = ui::Choice::new("whose", 2, Some(view.own_language.into()), window, cx);
    let items = [("whose-card", panel.text.card.as_str(), false), ("whose-window", "Busycrab", true)];
    let items = items.into_iter().enumerate().map(|(i, (id, label, own))| {
        ui::segment(&choice, i, id, label, window, cx).on_click(cx.listener(move |this, _, _, cx| {
            this.own_language = own;
            cx.notify();
        }))
    });
    let items = items.collect::<Vec<_>>();
    choice.group(ui::segments("whose", &panel.languages.title), 1, ui::CHOSEN, ui::CLEAR).children(items)
}

fn languages(
    view: &Busycrab,
    panel: &Panel,
    width: Pixels,
    window: &mut Window,
    cx: &mut Context<Busycrab>,
) -> Stateful<Div> {
    let list = if view.own_language { &panel.languages.panel } else { &panel.languages.card };
    let names = list.iter().skip(1).map(|t| t.label.as_str());
    let columns = ui::columns(names, 28., width, 4);
    let choice = ui::Choice::new("languages", list.len(), list.iter().position(|t| t.checked), window, cx);
    let item = |(index, toggle): (usize, &Toggle)| {
        let id = toggle.id.clone();
        ui::segment(&choice, index, SharedString::from(id.clone()), &toggle.label, window, cx)
            .min_h(px(32.))
            .on_click(cx.listener(move |this, _, _, cx| this.press(&id, cx)))
    };
    let mut items = list.iter().enumerate().map(item).collect::<Vec<_>>();
    // The first entry follows Windows.
    let rest = items.split_off(items.len().min(1));
    let group = div().id("languages").role(Role::RadioGroup).aria_label(panel.languages.title.clone());
    choice
        .group(group, columns.into(), ui::CHOSEN, ui::FILL)
        .flex()
        .flex_col()
        .gap(px(5.))
        .children(items)
        .child(div().grid().grid_cols(columns).gap(px(5.)).children(rest))
}

pub fn troubleshooter(view: &Busycrab, panel: &Panel, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let checks = &view.checks;
    let healthy = !checks.list.is_empty() && checks.list.iter().all(|c| c.ok != Some(false));
    let faded = motion::ease(key("checks", "running"), if checks.running { 0.5 } else { 1. }, motion::CALM, window, cx);
    let wave = motion::wave(key(("checks", checks.round), "wave"), window, cx);
    let last = checks.list.len().max(2) - 1;
    let lines = checks.list.iter().enumerate().map(|(i, check)| {
        let t = motion::stagger(wave, i as f32 / last as f32);
        line(check).relative().top(px(6. * (1. - t))).opacity(t)
    });
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(
            div().flex().items_center().justify_between().gap(px(16.)).child(ui::heading(&panel.text.doctor)).child(
                ui::button("check", &panel.text.check, ui::FILL, window, cx)
                    .opacity(faded)
                    .on_click(cx.listener(|this, _, _, cx| this.check(cx))),
            ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .opacity(faded)
                // The first round takes seconds: lines in the shape of the answer.
                .when(checks.running && checks.list.is_empty(), |s| {
                    s.children([150., 110., 190., 130.].map(|width| {
                        div().h(px(18.)).flex().items_center().gap(px(12.)).children(
                            [8., width].map(|w| div().w(px(w)).h(px(8.)).rounded_full().bg(rgba(ui::FILL_HOVER))),
                        )
                    }))
                })
                .children(healthy.then(|| ui::strong(&panel.text.healthy)))
                .children(lines),
        )
}

/// The mark differs in shape as well as in colour.
fn line(check: &Check) -> Div {
    let (mark, color) = match check.ok {
        Some(true) => ("✓", ui::GREEN),
        Some(false) => ("!", ui::LINK),
        None => ("•", ui::GREY),
    };
    let mark =
        ui::strong(mark).font_family(ui::SYMBOLS).flex_none().w(px(14.)).flex().justify_center().text_color(rgb(color));
    div().flex().gap(px(8.)).child(mark).child(div().flex_1().min_w_0().child(check.name.clone()).children(
        (!check.fix.is_empty()).then(|| div().text_size(px(12.)).text_color(rgb(ui::MUTED)).child(check.fix.clone())),
    ))
}
