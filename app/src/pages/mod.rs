pub mod animations;
pub mod card;
pub mod daily;
pub mod preview;
pub mod settings;
pub mod stats;

use crate::{motion, ui};
use gpui::{App, IntoElement, Window, div, prelude::*, px, rgb};

/// Before the first state.json: the service or its command line tool is still writing it.
pub fn waiting(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let bright = 0.5 + 0.5 * motion::breathe("waiting", window, cx);
    let height = (window.viewport_size().height - px(48.)).max(px(100.));
    div()
        .h(height)
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(ui::MUTED))
        .opacity(bright)
        .child(ui::strong("Busycrab").text_size(px(15.)))
}
