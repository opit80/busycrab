//! The card the way Discord draws it on a profile, with the same words and sizes: the live one in the
//! left column and the one of any state in the preview.
use crate::film::Film;
use crate::motion::{self, key};
use crate::screen::{Screens, Thing, elapsed, flying, room};
use crate::ui;
use crate::view::{art_path, now};
use gpui::{
    App, Bounds, Context, Div, Entity, FontWeight, Image, ImageFormat, ObjectFit, Pixels, SharedString, Window, div,
    img, prelude::*, px, rgb,
};
use std::sync::{Arc, LazyLock};

pub const TIMER: u32 = 0x7ab097;
/// How far a new line comes from the side.
const LINE_WAY: f32 = 22.;

pub struct Card<'a> {
    /// Names what moves in it.
    pub name: &'static str,
    pub screens: &'a Screens,
    pub film: &'a Entity<Film>,
    pub heading: &'a str,
    pub title: String,
    pub details: &'a str,
    pub line: &'a str,
    /// The line grows with every key, so it does not fade in.
    pub typed: bool,
    /// The side a new line comes from: 1 the right, -1 the left, 0 nowhere.
    pub toward: f32,
    /// How far the line is pulled aside.
    pub pull: f32,
    /// From 1 to 0 after the user has switched the line on.
    pub fresh: f32,
    pub hover: &'a str,
    pub badge: &'a str,
    pub badge_hover: &'a str,
    /// Its words come in anew when this changes.
    pub scene: SharedString,
    /// Where they come from, in pixels.
    pub way: f32,
    /// The width of the large picture.
    pub picture: Pixels,
    /// How far the card itself has come in.
    pub enter: f32,
    /// From 0 to 1 for a card that is not on Discord.
    pub dim: f32,
    /// Stands in place of the three dots as far as it is dimmed.
    pub note: &'a str,
    /// Epoch milliseconds.
    pub start: Option<i64>,
    /// The least height beside the picture, so that a longer line moves nothing below the card.
    pub height: Pixels,
    /// Where the picture comes from.
    pub flight: Option<Bounds<Pixels>>,
}

impl Card<'_> {
    pub fn draw(self, window: &mut Window, cx: &mut App) -> Div {
        let seen = 1. - 0.2 * self.dim;
        let scene = motion::enter(key(self.scene.clone(), "scene"), motion::CALM, window, cx);
        // Words that move are legible from the start.
        let bright = if self.way == 0. { scene } else { 0.25 + 0.75 * scene };
        let line = SharedString::from(format!("{}{}", self.name, if self.typed { "" } else { self.line }));
        let line = motion::enter(key(line, "line"), motion::CALM, window, cx);
        let text = |text: &str| div().line_clamp(3).text_ellipsis().child(text.to_owned());
        let dot = || div().size(px(3.5)).rounded_full().bg(rgb(ui::SOFT));
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .text_size(px(13.5))
            .line_height(px(17.5))
            .child(ui::strong(&self.title).text_size(px(15.)).line_height(px(20.)).truncate().opacity(seen))
            .child(
                div()
                    .relative()
                    .left(px(self.way * (1. - scene)))
                    .children((!self.details.is_empty()).then(|| text(self.details).opacity(bright * seen)))
                    .children((!self.line.is_empty()).then(|| {
                        let away = 1. - (self.pull.abs() / 120.).min(0.7);
                        let ground =
                            div().absolute().top(px(1.)).bottom(px(-1.)).left(px(-5.)).right_0().rounded(px(5.));
                        div()
                            .relative()
                            .left(px(self.pull + LINE_WAY * self.toward * (1. - line)))
                            .opacity(bright.min(line) * seen * away)
                            .when(self.fresh > 0., |s| s.child(ground.bg(rgb(ui::CHOSEN)).opacity(self.fresh)))
                            .child(text(self.line).relative())
                    })),
            )
            .children(self.start.map(|start| {
                let time = div().relative().flex_1().h(px(17.5));
                let time = if motion::is_still() {
                    time.child(ui::numbers(elapsed(now() - start)))
                } else {
                    time.child(room(self.screens, Thing::Timer(start), self.enter * seen))
                };
                div()
                    .mt(px(3.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_color(rgb(TIMER))
                    .child(img(gamepad()).flex_none().size(px(15.)))
                    .child(time)
            }));
        let (dots, note) = if self.note.is_empty() { (1., 0.) } else { motion::swap(self.dim) };
        let heading = div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).child(self.heading.to_owned());
        div()
            .flex_none()
            .p(px(12.))
            .rounded(px(12.))
            .bg(rgb(ui::CARD))
            .opacity(self.enter)
            .flex()
            .flex_col()
            .gap(px(9.))
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(16.))
                    .child(heading.flex_none())
                    .when(note > 0., |s| s.child(ui::heading(self.note).min_w_0().truncate().opacity(note)))
                    .child(div().absolute().right(px(2.)).flex().gap(px(3.)).opacity(dots).children([
                        dot(),
                        dot(),
                        dot(),
                    ])),
            )
            .child(
                div()
                    .min_h(self.height)
                    .flex()
                    .items_center()
                    .gap(px(13.))
                    .child(self.picture(window, cx))
                    .child(words),
            )
    }

    /// Room for the moving picture and its badge.
    fn picture(&self, window: &mut Window, cx: &mut App) -> Div {
        let (size, seen) = (self.picture, 1. - 0.5 * self.dim);
        let badge = art_path(self.badge);
        let content = if motion::is_still() {
            // It moves with what is in the hand.
            let badge = badge.map(|path| {
                let ring = div().absolute().right(px(-6.)).bottom(px(-6.)).size(size * 0.35 + px(6.)).p(px(3.));
                ring.rounded_full().bg(rgb(ui::CARD)).child(img(path).size_full().opacity(seen))
            });
            let frame = self.film.read(cx).frame(cx);
            let frame = frame.map(|f| img(f).size_full().object_fit(ObjectFit::Cover).rounded(size * 0.09));
            div().size_full().relative().children(frame.map(|f| f.opacity(seen))).children(badge)
        } else {
            let badge = badge.map(|path| (path, self.enter));
            let thing = Thing::Film { film: self.film.clone(), badge };
            let room = match self.flight {
                Some(from) => {
                    let id = SharedString::from(format!("{:?}-{}", from.origin, self.scene));
                    let t = motion::enter(key(id, "flight"), motion::LONG, window, cx);
                    // It is there all the way; the card comes in around it.
                    let opacity = self.enter + (1. - self.enter) * (1. - t);
                    flying(self.screens, thing, opacity * seen, from, t).into_any_element()
                }
                None => room(self.screens, thing, self.enter * seen).into_any_element(),
            };
            div().size_full().relative().child(room)
        };
        let tip = |id: &str, text: &str| {
            let text = SharedString::from(text.to_owned());
            div()
                .id(SharedString::from(format!("{}-{id}", self.name)))
                .absolute()
                .when(!text.is_empty(), |place| place.tooltip(move |_, cx| cx.new(|_| Tip(text.clone())).into()))
        };
        div()
            .relative()
            .flex_none()
            .size(size)
            .child(content)
            .child(tip("picture", self.hover).inset_0())
            .child(tip("badge", self.badge_hover).right(px(-3.)).bottom(px(-3.)).size(size * 0.35))
    }
}

/// What Discord shows for a picture under the pointer.
pub struct Tip(pub SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(240.))
            .px(px(10.))
            .py(px(7.))
            .rounded(px(8.))
            .bg(rgb(0x3a3936))
            .shadow_md()
            .text_size(px(12.5))
            .line_height(px(17.))
            .text_center()
            .text_color(rgb(ui::TEXT))
            .child(self.0.clone())
    }
}

fn gamepad() -> Arc<Image> {
    static ICON: LazyLock<Arc<Image>> =
        LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Svg, include_bytes!("gamepad.svg").to_vec())));
    ICON.clone()
}
