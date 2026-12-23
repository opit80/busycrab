use crate::model::{Group, Panel};
use crate::motion;
use crate::ui;
use crate::view::{Busycrab, Editor};
use gpui::{Context, Div, Focusable, MouseButton, Pixels, SharedString, Window, div, prelude::*, px, rgb, rgba};
use gpui_component::input::Input;

/// The placeholders `ownLine` knows, see src/config.ts.
pub const VARIABLES: [&str; 9] =
    ["{model}", "{tokens}", "{month}", "{total}", "{time}", "{added}", "{removed}", "{streak}", "{rank}"];

fn titled(title: &str) -> Div {
    div().flex().flex_col().gap(px(10.)).child(ui::heading(title).text_size(px(13.)))
}

/// Equal boxes in full rows.
pub fn group(group: &Group, width: Pixels, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let count = group.items.len();
    let labels = group.items.iter().map(|t| t.label.as_str());
    let fit = ui::columns(labels, 60., width, 4).into();
    let columns = (1..=fit).rev().find(|n| count.is_multiple_of(*n)).unwrap_or(1);
    let tiles = group.items.iter().map(|toggle| {
        let id = toggle.id.clone();
        ui::tile(SharedString::from(id.clone()), &toggle.label, toggle.checked, window, cx)
            .on_click(cx.listener(move |this, _, _, cx| this.press(&id, cx)))
    });
    let tiles = tiles.collect::<Vec<_>>();
    titled(&group.title).child(div().grid().grid_cols(columns as u16).gap(px(8.)).children(tiles))
}

pub fn tone(group: &Group, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let chosen = group.items.iter().position(|t| t.checked);
    let choice = ui::Choice::new("tone", group.items.len(), chosen, window, cx);
    let segments = group.items.iter().enumerate().map(|(i, toggle)| {
        let id = toggle.id.clone();
        ui::segment(&choice, i, SharedString::from(id.clone()), &toggle.label, window, cx)
            .flex_1()
            .min_h(px(32.))
            .justify_center()
            .on_click(cx.listener(move |this, _, _, cx| this.press(&id, cx)))
    });
    let segments = segments.collect::<Vec<_>>();
    let row = choice.group(ui::segments("tone", &group.title), 1, ui::CHOSEN, ui::CLEAR);
    titled(&group.title).child(row.children(segments))
}

pub fn field(view: &Busycrab, panel: &Panel, id: &str, window: &mut Window, cx: &mut Context<Busycrab>) -> Option<Div> {
    let field = panel.fields().find(|f| f.id == id)?;
    let editor = view.find(id)?;
    Some(titled(&field.label).child(input(editor, &field.label, 0., window, cx)))
}

/// A text field that shows a green edge and a tick for a moment once its text is saved.
/// `leaving`: from 0 to 1 while a second press on Reset would clear it.
pub fn input(editor: &Editor, label: &str, leaving: f32, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let state = editor.input.clone();
    let focus = editor.input.read(cx).focus_handle(cx);
    let hover = motion::Hover::new(SharedString::from(format!("{}-field", editor.id)), window, cx);
    let warning = (leaving > 0.)
        .then(|| div().absolute().inset_0().rounded(px(7.)).border_1().border_color(rgb(ui::LINK)).opacity(leaving));
    let saved = motion::flash(&editor.id, editor.saves(), window, cx);
    let tick = (saved > 0.).then(|| {
        div()
            .absolute()
            .inset_0()
            .rounded(px(7.))
            .border_1()
            .border_color(rgb(ui::GREEN))
            .opacity(saved)
            .flex()
            .items_center()
            .justify_end()
            .child(div().mr(px(1.)).px(px(8.)).rounded(px(6.)).bg(rgb(0x30302e)).text_color(rgb(ui::GREEN)).child("✓"))
    });
    let field = div()
        .id(SharedString::from(format!("{}-field", editor.id)))
        .relative()
        .rounded(px(7.))
        .bg(motion::blend(ui::veil(ui::FILL, ui::FILL_HOVER, hover.t), ui::CHOSEN, leaving * 0.6))
        .child(ui::reach(focus))
        .child(
            Input::new(&editor.input)
                .min_h(px(34.))
                .bg(rgba(ui::CLEAR))
                .text_size(px(13.))
                .aria_label(label.to_owned())
                .disabled(motion::is_still())
                .on_paste(move |item, window, cx| Editor::paste(&state, item, window, cx)),
        )
        .children(warning)
        .children(tick);
    div().child(hover.on(field))
}

pub fn variables(panel: &Panel, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let names = VARIABLES.map(|name| {
        ui::chip(name, name, false, window, cx)
            .min_h(px(24.))
            .px(px(7.))
            .py(px(1.))
            .text_size(px(12.))
            // The field keeps the focus, so its text is not sent half finished.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |this, _, window, cx| {
                if let Some(editor) = this.find("ownLine") {
                    editor.insert(name, window, cx);
                }
            }))
    });
    div()
        .mt(px(12.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(ui::heading(&panel.text.variables))
        .child(ui::chips().children(names))
}
