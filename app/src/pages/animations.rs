use crate::model::Panel;
use crate::motion::{self, key};
use crate::pages::card::input;
use crate::ui;
use crate::view::{ARMED, Busycrab, Editor, Reset};
use gpui::{
    AnyElement, Context, Div, IntoElement, Pixels, Role, SharedString, Window, div, prelude::*, px, relative, rgba,
};

const GAP: f32 = 12.;
const WARNING: u32 = 0xb4512f;

pub fn render(view: &Busycrab, panel: &Panel, width: Pixels, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let width = f32::from(width);
    let columns = ((width + GAP) / (270. + GAP)).max(1.) as u16;
    // The first group is on the card page.
    let group = panel.editor.groups.get(1);
    let armed = view.armed(Reset::Texts).is_some();
    let warning = motion::ease(key("reset", "armed"), if armed { 1. } else { 0. }, motion::QUICK, window, cx);
    let any = group.is_some_and(|g| g.fields.iter().any(|f| view.has_text(f, cx)));
    let reset = reset(view, Reset::Texts, &panel.editor.reset, any, warning, window, cx);
    let tiles =
        group.into_iter().flat_map(|g| &g.fields).filter_map(|field| {
            let index = view.editors.iter().position(|e| e.id == field.id)?;
            let editor = &view.editors[index];
            let id = SharedString::from(field.id.clone());
            let lift = motion::ease(
                key(id.clone(), "lift"),
                if view.hovered == Some(index) { 1. } else { 0. },
                motion::QUICK,
                window,
                cx,
            );
            let picture = picture(view, &field.id, &field.label, editor, window, cx);
            let tile =
                div()
                    .relative()
                    .top(px(-3. * lift))
                    .p(px(12.))
                    .rounded(px(14.))
                    .bg(motion::mix(0x2d2d2b, 0x343431, lift))
                    .when(lift > 0., |s| s.shadow_md())
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(picture)
                    .child(div().flex_1().min_w_0().flex().flex_col().gap(px(8.)).child(field.label.clone()).child(
                        input(editor, &field.label, if view.has_text(field, cx) { warning } else { 0. }, window, cx),
                    ));
            // The outer box stays put, so the edge of a lifted tile does not leave the pointer.
            Some(div().id(id).on_hover(cx.listener(move |this, on, _, cx| this.hover(index, *on, cx))).child(tile))
        });
    let tiles = tiles.collect::<Vec<_>>();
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
                .my(px(-7.))
                .child(ui::heading(group.map_or("", |g| &g.title)))
                .child(reset),
        )
        .child(div().grid().grid_cols(columns).gap(px(GAP)).children(tiles))
}

/// Leads to the preview of its state, if that is anywhere.
fn picture(
    view: &Busycrab,
    id: &str,
    label: &str,
    editor: &Editor,
    window: &mut Window,
    cx: &mut Context<Busycrab>,
) -> AnyElement {
    let place = SharedString::from(format!("film-{id}"));
    let film = div()
        .relative()
        .flex_none()
        .size(px(88.))
        .children(editor.film.clone())
        .child(motion::place(&view.arrange.places, place.clone()));
    if !view.has_preview(id) {
        return film.into_any_element();
    }
    let state = id.to_owned();
    let (button, _) = ui::press(place, Role::Button, window, cx);
    button
        .aria_label(label.to_owned())
        .flex_none()
        .m(px(-3.))
        .p(px(2.))
        .rounded(px(15.))
        .child(film)
        .on_click(cx.listener(move |this, _, window, cx| this.preview_from(&state, window, cx)))
        .into_any_element()
}

/// The first press fills the button and starts a line that runs out; a second press before its end
/// takes everything back. With nothing to take back there is nothing to press.
pub fn reset(
    view: &Busycrab,
    what: Reset,
    label: &str,
    any: bool,
    warning: f32,
    window: &mut Window,
    cx: &mut Context<Busycrab>,
) -> impl IntoElement + use<> {
    let there = motion::ease(key(what.name(), "any"), if any { 1. } else { 0. }, motion::CALM, window, cx);
    let left = view.armed(what).map(|armed| {
        let t = 1. - motion::countdown((what.name(), armed.round), ARMED, window, cx);
        div()
            .absolute()
            .left(px(10.))
            .right(px(10.))
            .bottom(px(3.))
            .h(px(2.))
            .child(div().h_full().w(relative(t)).rounded_full().bg(rgba(0xffffffb0)))
    });
    ui::button(what.name(), label, ui::CLEAR, window, cx)
        .debug_selector(|| what.name().into())
        .mr(px(-12. * (1. - warning)))
        .bg(motion::blend(rgba(ui::CLEAR), WARNING, warning))
        .text_color(motion::mix(ui::LINK, 0xffffff, warning))
        // The one for the arrangement is only there while it is of use.
        .opacity(if what == Reset::Texts { 0.4 + 0.6 * there } else { there })
        .when(!any, |s| s.cursor_default())
        .when(any, |s| s.on_click(cx.listener(move |this, _, window, cx| this.press_reset(what, window, cx))))
        .children(left)
}
