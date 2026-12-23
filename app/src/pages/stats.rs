use crate::model::{Hours, Tile, Week};
use crate::motion::{self, key};
use crate::pages::daily::SHADES;
use crate::ui;
use crate::view::Busycrab;
use gpui::{Context, Div, Pixels, Window, div, prelude::*, px, rgb};

pub fn tiles(tiles: &[Tile], window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let tiles = tiles.iter().map(|tile| {
        div()
            .flex_1()
            .min_w(px(130.))
            .child(ui::heading(&tile.label))
            .child(
                ui::counting(motion::number(&tile.label, &tile.value, window, cx))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(22.)),
            )
            .children((!tile.note.is_empty()).then(|| ui::heading(&tile.note)))
    });
    let tiles = tiles.collect::<Vec<_>>();
    div().flex().flex_wrap().gap(px(24.)).children(tiles)
}

fn section(title: &str) -> Div {
    div().flex().flex_col().gap(px(12.)).child(ui::strong(title))
}

fn label(text: &str) -> Div {
    div().absolute().top_0().whitespace_nowrap().text_size(px(12.)).text_color(rgb(ui::MUTED)).child(text.to_owned())
}

pub fn bars(
    hours: &Hours,
    hovered: Option<usize>,
    width: Pixels,
    window: &mut Window,
    cx: &mut Context<Busycrab>,
) -> Div {
    const HEIGHT: f32 = 110.;
    const TIP: f32 = 150.;
    let width = f32::from(width);
    let count = hours.bars.len();
    let step = (width + 6.) / count.max(1) as f32;
    let height = |h: f32| if h.is_finite() { (h.clamp(0., 1.) * HEIGHT).max(2.) } else { 2. };
    let wave = motion::wave(key("hours", "wave"), window, cx);

    // Above the bar under the pointer, or above the busiest one.
    let shown = hovered.unwrap_or(hours.busiest);
    let tip = hours.bars.get(shown).map(|hour| {
        let middle = shown as f32 * step + (step - 6.) / 2.;
        let x = motion::glide(key("hour", "x"), (middle - TIP / 2.).clamp(0., (width - TIP).max(0.)), window, cx);
        // Above its neighbours too, as far as the text reaches over them.
        let reach = (56. / step).ceil() as usize;
        let near = hours.bars.iter().take(shown + reach + 1).skip(shown.saturating_sub(reach));
        let top = near.map(|h| height(h.height)).fold(height(hour.height), f32::max);
        let y = motion::glide(key("hour", "y"), HEIGHT - top, window, cx);
        // Near an edge the text leans towards its bar.
        let lean = ((middle - x - TIP / 2.) * 0.7).clamp(-TIP / 2., TIP / 2.);
        div()
            .absolute()
            .top(px(y))
            .left(px(x + lean))
            .w(px(TIP))
            .flex()
            .justify_center()
            .gap(px(6.))
            .text_size(px(12.))
            .line_height(px(18.))
            .whitespace_nowrap()
            .child(div().text_color(rgb(ui::MUTED)).child(hour.label.clone()))
            .child(ui::numbers(hour.text.clone()))
    });
    let bars = hours.bars.iter().enumerate().map(|(i, hour)| {
        let on = motion::ease(key(("hour", i), "on"), if i == shown { 1. } else { 0. }, motion::QUICK, window, cx);
        let rise = motion::stagger(wave, i as f32 / count as f32);
        div()
            .id(("hour", i))
            .flex_1()
            .h_full()
            .pr(px(6.))
            .flex()
            .items_end()
            .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                if *on {
                    this.hour = Some(i);
                } else if this.hour == Some(i) {
                    this.hour = None;
                }
                cx.notify();
            }))
            .child(
                div()
                    .w_full()
                    .h(px(height(hour.height) * rise))
                    .rounded(px(3.))
                    .bg(motion::mix(SHADES[2], SHADES[4], on)),
            )
    });
    let bars = bars.collect::<Vec<_>>();
    section(&hours.title)
        .child(div().relative().child(div().flex().mr(px(-6.)).h(px(HEIGHT + 22.)).children(bars)).children(tip))
        .child(div().relative().mt(px(-6.)).h(px(18.)).children(
            hours.bars.iter().enumerate().step_by(6).map(|(i, hour)| label(&hour.label).left(px(step * i as f32))),
        ))
}

pub fn table(week: &Week) -> Div {
    let row =
        |cells: &[String]| {
            div().flex().gap(px(12.)).py(px(7.)).children(cells.iter().enumerate().map(|(i, text)| {
                div().flex_1().min_w_0().when(i > 0, |s| s.text_right()).child(ui::numbers(text.clone()))
            }))
        };
    section(&week.title).child(
        div()
            .child(row(&week.columns).text_size(px(12.)).text_color(rgb(ui::MUTED)))
            .children(week.rows.iter().map(|cells| row(cells).border_t_1().border_color(rgb(0x363530)))),
    )
}
