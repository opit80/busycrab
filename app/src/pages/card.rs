use crate::model::{Group, Panel, Toggle};
use crate::motion;
use crate::ui;
use crate::view::{Busycrab, Editor};
use gpui::{Context, Div, Focusable, MouseButton, Pixels, Role, SharedString, Window, div, prelude::*, px, rgb, rgba};
use gpui_component::input::Input;

/// The placeholders `ownLine` knows, see src/config.ts.
pub const VARIABLES: [&str; 9] =
    ["{model}", "{tokens}", "{month}", "{total}", "{time}", "{added}", "{removed}", "{streak}", "{rank}"];

/// From here on two sheets stand side by side.
const TWO: Pixels = px(460.);

pub fn titled(title: &str) -> Div {
    div().flex().flex_col().gap(px(10.)).child(ui::heading(title).text_size(px(13.)))
}

/// Switches in one or two sheets side by side. `id` names them; `lit`: how far the card shows what each is about.
pub fn options(
    toggles: &[Toggle],
    width: Pixels,
    id: impl Fn(&Toggle) -> SharedString,
    lit: impl Fn(&Toggle) -> bool,
    window: &mut Window,
    cx: &mut Context<Busycrab>,
) -> Div {
    let columns = if width >= TWO { 2 } else { 1 };
    let most = toggles.len().div_ceil(columns).max(1);
    let sheets = toggles.chunks(most).map(|part| {
        let rows = part.iter().enumerate().map(|(i, toggle)| {
            let (id, press) = (id(toggle), toggle.id.clone());
            let lit = if lit(toggle) { 1. } else { 0. };
            let lit = motion::ease(motion::key(id.clone(), "lit"), lit, motion::CALM, window, cx);
            ui::option(id, toggle, i == 0, lit, window, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.press(&press, cx)))
        });
        let rows = rows.collect::<Vec<_>>();
        ui::sheet().flex_1().min_w_0().children(rows)
    });
    let sheets = sheets.collect::<Vec<_>>();
    div().flex().items_start().gap(px(10.)).children(sheets)
}

pub fn look(group: &Group, width: Pixels, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    titled(&group.title).child(options(&group.items, width, |t| t.id.clone().into(), |_| false, window, cx))
}

/// Each tone with the words it would use.
pub fn tone(group: &Group, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let chosen = group.items.iter().position(|t| t.checked);
    let choice = ui::Choice::new("tone", group.items.len(), chosen, window, cx);
    let rows = group.items.iter().enumerate().map(|(i, toggle)| {
        let id = toggle.id.clone();
        let name = format!("{}: {}", toggle.label, toggle.note);
        let (row, t, hover) = choice.item(i, SharedString::from(id.clone()), &name, Role::RadioButton, window, cx);
        row.min_h(px(48.))
            .px(px(11.))
            .py(px(6.))
            .rounded(px(9.))
            .flex()
            .items_center()
            .bg(ui::veil(ui::CLEAR, ui::FILL_HOVER, hover * (1. - t)))
            .child(ui::said(
                &toggle.label,
                &toggle.note,
                motion::mix(ui::OFF, ui::ON_CHOSEN, t),
                motion::mix(ui::MUTED, 0xe0beb0, t),
            ))
            .on_click(cx.listener(move |this, _, _, cx| this.press(&id, cx)))
    });
    let rows = rows.collect::<Vec<_>>();
    let sheet = ui::sheet().id("tone").role(Role::RadioGroup).aria_label(group.title.clone());
    titled(&group.title).child(choice.group(sheet, 1, ui::CHOSEN, ui::CLEAR).children(rows))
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
