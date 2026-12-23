//! What moves on its own lies above the two panes: pictures and timers. A pane only leaves room for them,
//! so a new frame or second does not lay out the window.
use crate::film::{self, Film, Small};
use crate::replica::TIMER;
use crate::ui;
use crate::view::now;
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Context, Corners, Entity, EntityId, Hsla, IntoElement,
    Pixels, RenderImage, SharedString, Subscription, TextAlign, Window, canvas, div, fill, img, point, prelude::*, px,
    rgb,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone)]
pub enum Thing {
    /// The large picture of a card with its badge and how far that has come in.
    Film {
        film: Entity<Film>,
        badge: Option<(PathBuf, f32)>,
    },
    Small(Entity<Small>),
    /// The time since then, in epoch milliseconds.
    Timer(i64),
    /// Something that lies on a moving picture.
    Element(Rc<dyn Fn() -> AnyElement>),
}

#[derive(Clone)]
pub struct Screen {
    pub thing: Thing,
    pub bounds: Bounds<Pixels>,
    pub opacity: f32,
    /// What the window shows of the pane there.
    clip: Bounds<Pixels>,
}

/// The rooms of one pane, noted anew each time it is laid out.
pub type Screens = Rc<RefCell<Vec<Screen>>>;

/// Leaves room for something as large as its parent.
pub fn room(screens: &Screens, thing: Thing, opacity: f32) -> impl IntoElement + use<> {
    flying(screens, thing, opacity, Bounds::default(), 1.)
}

/// The same for something that is at `t` of its way here `from` somewhere else.
pub fn flying(screens: &Screens, thing: Thing, opacity: f32, from: Bounds<Pixels>, t: f32) -> impl IntoElement + use<> {
    let screens = screens.clone();
    canvas(
        move |bounds, window, _| {
            let clip = window.content_mask().bounds;
            let size = from.size + (bounds.size - from.size).map(|d| d * t);
            let origin = from.origin + (bounds.origin - from.origin).map(|d| d * t);
            let bounds = Bounds::new(origin, size);
            screens.borrow_mut().push(Screen { thing, bounds, opacity, clip });
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset_0()
}

/// Draws what the panes have left room for. Its own view, so a new frame draws nothing else.
pub struct Overlay {
    screens: [Screens; 2],
    /// The pictures on the screen: each of them asks for its new frames.
    watched: HashMap<EntityId, Subscription>,
    badges: HashMap<PathBuf, Option<Arc<RenderImage>>>,
}

enum Drawn {
    /// Only its frame has changed: painted without any layout.
    Plain(Screen),
    /// While something fades.
    Element(AnyElement, Bounds<Pixels>),
}

impl Overlay {
    pub fn new(screens: [Screens; 2]) -> Self {
        Self { screens, watched: HashMap::new(), badges: HashMap::new() }
    }

    fn all(&mut self, cx: &mut Context<Self>) -> Vec<Screen> {
        // The column lies above the page.
        let all = [1, 0].into_iter().flat_map(|i| self.screens[i].borrow().clone()).collect::<Vec<_>>();
        let mut watched = HashMap::new();
        for screen in &all {
            let id = match &screen.thing {
                Thing::Film { film, .. } => film.entity_id(),
                Thing::Small(small) => small.entity_id(),
                Thing::Timer(_) | Thing::Element(_) => continue,
            };
            let watch = self.watched.remove(&id).unwrap_or_else(|| match &screen.thing {
                Thing::Small(small) => cx.observe(small, |_, _, cx| cx.notify()),
                Thing::Film { film, .. } => cx.observe(film, |_, _, cx| cx.notify()),
                Thing::Timer(_) | Thing::Element(_) => unreachable!(),
            });
            watched.insert(id, watch);
        }
        self.watched = watched;
        let seen = |s: &Screen| s.opacity > 0. && !s.clip.intersect(&s.bounds).is_empty();
        all.into_iter().filter(seen).collect()
    }

    fn badge(&mut self, path: &Path, size: Pixels, window: &Window) -> Option<Arc<RenderImage>> {
        let side = (f32::from(size) * window.scale_factor()).round() as u32;
        self.badges.entry(path.join(side.to_string())).or_insert_with(|| film::still(path, side)).clone()
    }
}

impl Render for Overlay {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (before, view) = (cx.entity(), cx.entity());
        canvas(
            move |_, window, cx| {
                let screens = before.update(cx, |this, cx| this.all(cx));
                let draw = |screen: Screen| {
                    let steady = match &screen.thing {
                        Thing::Film { film, badge } => {
                            film.read(cx).is_steady() && badge.as_ref().is_none_or(|(_, shown)| *shown >= 1.)
                        }
                        Thing::Element(_) => false,
                        _ => true,
                    };
                    if steady && screen.opacity >= 1. || matches!(screen.thing, Thing::Timer(_)) {
                        return Drawn::Plain(screen);
                    }
                    let mut element = draw(&screen, cx);
                    let room = screen.bounds.size.map(AvailableSpace::Definite);
                    window.with_content_mask(Some(ContentMask { bounds: screen.clip }), |window| {
                        element.prepaint_as_root(screen.bounds.origin, room, window, cx);
                    });
                    Drawn::Element(element, screen.clip)
                };
                screens.into_iter().map(draw).collect::<Vec<_>>()
            },
            move |_, drawn, window, cx| {
                for drawn in drawn {
                    match drawn {
                        Drawn::Plain(screen) => {
                            window.with_content_mask(Some(ContentMask { bounds: screen.clip }), |window| {
                                plain(&view, &screen, window, cx);
                            });
                        }
                        Drawn::Element(mut element, bounds) => {
                            window.with_content_mask(Some(ContentMask { bounds }), |window| element.paint(window, cx));
                        }
                    }
                }
            },
        )
        .size_full()
    }
}

/// Without a layout: only what needs none.
fn plain(view: &Entity<Overlay>, screen: &Screen, window: &mut Window, cx: &mut App) {
    let bounds = screen.bounds;
    let picture = |bounds: Bounds<Pixels>, radius: Pixels, picture: Option<Arc<RenderImage>>, window: &mut Window| {
        if let Some(picture) = picture {
            window.paint_image(bounds, bounds, Corners::all(radius), picture, 0, false).ok();
        }
    };
    match &screen.thing {
        Thing::Film { film, badge } => {
            let width = bounds.size.width;
            picture(bounds, width * ROUND, film.read(cx).frame(cx), window);
            if let Some((path, _)) = badge {
                let size = width * BADGE;
                let place = |out: f32, size: Pixels| {
                    let corner = bounds.bottom_right() + point(px(out), px(out));
                    Bounds::new(corner - point(size, size), gpui::size(size, size))
                };
                let ring = place(RING * 2., size + px(RING * 2.));
                window.paint_quad(fill(ring, rgb(ui::CARD)).corner_radii(Corners::all(ring.size.width / 2.)));
                let badge = view.update(cx, |this, _| this.badge(path, size, window));
                picture(place(RING, size), px(0.), badge, window);
            }
        }
        Thing::Small(small) => picture(bounds, px(film::ROUND), small.read(cx).frame(), window),
        Thing::Timer(start) => {
            let text = SharedString::from(elapsed(now() - start));
            let mut style = window.text_style();
            style.font_features = ui::tabular();
            style.color = Hsla::from(rgb(TIMER)).opacity(screen.opacity);
            let run = style.to_run(text.len());
            let line = window.text_system().shape_line(text, px(13.5), &[run], None);
            line.paint(bounds.origin, bounds.size.height, TextAlign::Left, None, window, cx).ok();
        }
        Thing::Element(_) => {}
    }
}

/// Of the corners of the large picture and the size of its badge, as parts of its width.
const ROUND: f32 = 0.09;
const BADGE: f32 = 0.35;
/// The ring that cuts the badge out of the picture, like Discord does.
const RING: f32 = 3.;

fn draw(screen: &Screen, cx: &App) -> AnyElement {
    let (size, opacity) = (screen.bounds.size, screen.opacity);
    match &screen.thing {
        Thing::Film { film, badge } => {
            let picture = film.read(cx);
            picture.radius.set(size.width * ROUND);
            picture.opacity.set(opacity);
            let badge = badge.clone().map(|(path, shown)| {
                div()
                    .absolute()
                    .right(px(-RING * 2.))
                    .bottom(px(-RING * 2.))
                    .size(size.width * BADGE + px(RING * 2.))
                    .p(px(RING))
                    .rounded_full()
                    .bg(rgb(ui::CARD))
                    .opacity(shown)
                    .child(img(path).size_full().opacity(opacity))
            });
            let film = div().size_full().opacity(opacity).child(film.clone());
            div().relative().size(size.width).child(film).children(badge).into_any_element()
        }
        Thing::Small(small) => {
            small.read(cx).opacity.set(opacity);
            div().size(size.width).child(small.clone()).into_any_element()
        }
        Thing::Element(element) => div().size_full().opacity(opacity).child(element()).into_any_element(),
        Thing::Timer(_) => div().into_any_element(),
    }
}

pub fn elapsed(milliseconds: i64) -> String {
    let s = milliseconds.max(0) / 1000;
    let (hours, minutes, seconds) = (s / 3600, s / 60 % 60, s % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

#[cfg(test)]
mod tests {
    use super::elapsed;

    #[test]
    fn the_timer_reads_like_the_one_on_discord() {
        assert_eq!(elapsed(10_137_000), "2:48:57");
        assert_eq!(elapsed(725_999), "12:05");
        assert_eq!((elapsed(9_000), elapsed(-5)), ("0:09".into(), "0:00".into()));
    }
}
