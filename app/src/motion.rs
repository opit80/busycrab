//! All motion in one place: how long, which curve, and what glides. Every value here continues from
//! where it is when its target changes, and jumps straight to the target when Windows animation
//! effects are off. Nothing asks for another frame once it has arrived.
use gpui::{
    AnyElement, App, Bounds, Corners, Div, Element, ElementId, Entity, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, Point, Rgba, SharedString, Stateful, StatefulInteractiveElement, Styled, Window,
    canvas, fill, point, px, rgb, rgba, size,
};
use gpui_base::{Presence, Spring, Transition, animation::ease_out_cubic, spring, transition};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

pub const QUICK: Duration = Duration::from_millis(140);
pub const CALM: Duration = Duration::from_millis(220);
pub const LONG: Duration = Duration::from_millis(340);
/// A staggered entrance: many parts, started one after the other. The last one is what the user came
/// for (today), so it must not be late.
pub const WAVE: Duration = Duration::from_millis(520);

/// Overshoots a little; for things with room around them.
fn lively() -> Spring {
    Spring::new(paced(Duration::from_millis(260))).with_damping(0.68).with_epsilon(0.01)
}
/// Arrives without overshoot; for boxes and positions.
fn smooth() -> Spring {
    Spring::new(paced(Duration::from_millis(240))).with_damping(0.9).with_epsilon(0.1)
}
/// Long enough to notice a tick, not in the way of anything.
const FLASH: Duration = Duration::from_millis(1200);

/// How much slower the `shot` build runs while it takes a film.
#[cfg(feature = "shot")]
static PACE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

#[cfg(feature = "shot")]
pub fn set_pace(slow: u32) {
    PACE.store(slow, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(feature = "shot")]
fn paced(time: Duration) -> Duration {
    time * PACE.load(std::sync::atomic::Ordering::Relaxed)
}

thread_local! {
    static STILL: Cell<bool> = const { Cell::new(false) };
}

/// Draws `content` as it is at rest: whatever is new in it is there at once, and nothing takes the keyboard.
pub fn still<R>(on: bool, content: impl FnOnce() -> R) -> R {
    let before = STILL.replace(on || STILL.get());
    let result = content();
    STILL.set(before);
    result
}

pub fn is_still() -> bool {
    STILL.get()
}

/// Of an entrance.
fn arrival(time: Duration) -> Duration {
    if is_still() { Duration::ZERO } else { paced(time) }
}

#[cfg(not(feature = "shot"))]
fn paced(time: Duration) -> Duration {
    time
}

pub fn key(id: impl Into<ElementId>, channel: &'static str) -> (ElementId, SharedString) {
    (id.into(), channel.into())
}

/// A value that eases to `target`.
pub fn ease(id: (ElementId, SharedString), target: f32, time: Duration, window: &mut Window, cx: &mut App) -> f32 {
    transition(id, target, Transition::new(paced(time)), window, cx)
}

/// A colour that eases to the next one.
pub fn tint(id: &'static str, color: u32, window: &mut Window, cx: &mut App) -> Rgba {
    let Rgba { r, g, b, .. } = rgb(color);
    let mut part = |channel, v| ease(key(id, channel), v, CALM, window, cx);
    Rgba { r: part("r", r), g: part("g", g), b: part("b", b), a: 1. }
}

/// A slow swell between 0 and 1 for the first `BREATH` of a wait; then it rests, whatever happens.
pub fn breathe(id: &'static str, window: &mut Window, cx: &mut App) -> f32 {
    const BREATH: Duration = Duration::from_secs(20);
    let t = Presence::new(key(id, "breath"), true).transition(Transition::new(BREATH).ease(|t| t)).sample(window, cx);
    (1. - (t.progress * std::f32::consts::TAU * 10.).cos()) / 2.
}

/// 0 to 1 and back for a switch, with a small overshoot.
pub fn flip(id: (ElementId, SharedString), on: bool, window: &mut Window, cx: &mut App) -> f32 {
    spring(id, if on { 1. } else { 0. }, lively(), window, cx)
}

/// A position that follows the pointer: quicker, and never past its target.
pub fn chase(id: (ElementId, SharedString), target: f32, window: &mut Window, cx: &mut App) -> f32 {
    spring(id, target, Spring::new(paced(Duration::from_millis(150))).with_epsilon(0.1), window, cx)
}

/// A position in pixels.
pub fn glide(id: (ElementId, SharedString), target: f32, window: &mut Window, cx: &mut App) -> f32 {
    spring(id, target, smooth(), window, cx)
}

/// Goes with `target` until it is let go of, then glides on with a little life in it.
pub fn land(id: (ElementId, SharedString), target: f32, free: bool, window: &mut Window, cx: &mut App) -> f32 {
    let policy = Spring::new(paced(Duration::from_millis(300))).with_damping(0.82).with_epsilon(0.1);
    spring(id, target, policy.with_travel(free), window, cx)
}

/// 0 to 1 once, when the element with this id first appears.
pub fn enter(id: (ElementId, SharedString), time: Duration, window: &mut Window, cx: &mut App) -> f32 {
    Presence::new(id, true).transition(Transition::new(arrival(time))).sample(window, cx).progress
}

/// Like `enter` at an even speed; `stagger` shapes the parts.
pub fn wave(id: (ElementId, SharedString), window: &mut Window, cx: &mut App) -> f32 {
    Presence::new(id, true).transition(Transition::new(arrival(WAVE)).ease(|t| t)).sample(window, cx).progress
}

/// 0 to 1 at an even speed over a time the user has to act in; it runs with animation effects off too,
/// where it only starts and ends.
pub fn countdown(id: impl Into<ElementId>, time: Duration, window: &mut Window, cx: &mut App) -> f32 {
    if cx.reduce_motion() {
        return 0.;
    }
    Presence::new(key(id, "left"), true).transition(Transition::new(time).ease(|t| t)).sample(window, cx).progress
}

/// Fades in, stays a moment and fades out each time `round` goes up from 0.
pub fn flash(id: &str, round: usize, window: &mut Window, cx: &mut App) -> f32 {
    if round == 0 {
        return 0.;
    }
    let id = key(ElementId::NamedInteger(id.to_owned().into(), round as u64), "flash");
    let t = Presence::new(id, true).transition(Transition::new(paced(FLASH)).ease(|t| t)).sample(window, cx).progress;
    (t / 0.12).min(1.) * ((1. - t) / 0.45).min(1.)
}

/// The progress of part `at` (0 first, 1 last) of a wave. The last part starts after `SPREAD` of it.
pub fn stagger(wave: f32, at: f32) -> f32 {
    const SPREAD: f32 = 0.36;
    ease_out_cubic(((wave - at.clamp(0., 1.) * SPREAD) / (1. - SPREAD)).clamp(0., 1.))
}

/// Two texts in one place: the old one leaves before the new one comes, so they never overlap.
/// Returns the opacity of each at `t` (0 the first, 1 the second).
pub fn swap(t: f32) -> (f32, f32) {
    ((1. - 2. * t).clamp(0., 1.), (2. * t - 1.).clamp(0., 1.))
}

/// The pointer over one element, eased.
pub struct Hover {
    over: Entity<bool>,
    pub t: f32,
}

impl Hover {
    pub fn new(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Self {
        let id = id.into();
        let over = window.use_keyed_state(key(id.clone(), "over"), cx, |_, _| false);
        let t = ease(key(id, "hover"), if *over.read(cx) { 1. } else { 0. }, QUICK, window, cx);
        Self { over, t }
    }

    pub fn on(&self, element: Stateful<Div>) -> Stateful<Div> {
        let over = self.over.clone();
        element.on_hover(move |on, _, cx| {
            over.update(cx, |over, cx| {
                *over = *on;
                cx.notify();
            })
        })
    }
}

pub fn mix(from: u32, to: u32, t: f32) -> Rgba {
    let (a, b, t) = (rgb(from), rgb(to), t.clamp(0., 1.));
    let part = |a: f32, b: f32| a + (b - a) * t;
    Rgba { r: part(a.r, b.r), g: part(a.g, b.g), b: part(a.b, b.b), a: 1. }
}

/// `share` of an opaque colour over a translucent one.
pub fn blend(under: Rgba, over: u32, share: f32) -> Rgba {
    let (over, keep) = (rgb(over), 1. - share);
    let a = share + under.a * keep;
    let part = |u: f32, o: f32| if a > 0. { (o * share + u * under.a * keep) / a } else { 0. };
    Rgba { r: part(under.r, over.r), g: part(under.g, over.g), b: part(under.b, over.b), a }
}

/// The one number in an already worded text ("3,1 milyar", "$1.831").
#[derive(Debug, PartialEq)]
struct Number<'a> {
    before: &'a str,
    value: f32,
    form: Form,
    after: &'a str,
}

#[derive(Debug, PartialEq)]
enum Form {
    Whole,
    /// The mark and the number of digits behind it.
    Decimals(char, usize),
    /// The mark between thousands.
    Thousands(char),
}

impl<'a> Number<'a> {
    /// `None` for texts with no number or several ("15:00").
    fn parse(text: &'a str) -> Option<Self> {
        let digit = |c: char| c.is_ascii_digit();
        let (start, end) = (text.find(digit)?, text.rfind(digit)? + 1);
        let number = &text[start..end];
        let (form, plain) = match number.find(|c| !digit(c)).and_then(|i| number[i..].chars().next()) {
            None => (Form::Whole, number.to_owned()),
            Some(mark @ ('.' | ',' | '\u{a0}' | '\u{202f}')) => {
                let groups: Vec<_> = number.split(mark).collect();
                if groups[1..].iter().all(|g| g.len() == 3) {
                    (Form::Thousands(mark), groups.concat())
                } else if groups.len() == 2 {
                    (Form::Decimals(mark, groups[1].len()), groups.join("."))
                } else {
                    return None;
                }
            }
            Some(_) => return None,
        };
        Some(Self { before: &text[..start], value: plain.parse().ok()?, form, after: &text[end..] })
    }

    /// `mark`: how this text's thousands were separated before, for the way down from 1.694 to 251.
    fn show(&self, value: f32, mark: Option<char>) -> String {
        let form = match (&self.form, mark) {
            (Form::Whole, Some(mark)) if value >= 1000. => &Form::Thousands(mark),
            (form, _) => form,
        };
        let value = match *form {
            Form::Whole => format!("{value:.0}"),
            Form::Decimals(mark, places) => format!("{value:.places$}").replace('.', &mark.to_string()),
            Form::Thousands(mark) => {
                let digits = format!("{value:.0}");
                let groups = digits.as_bytes().rchunks(3).rev().map(String::from_utf8_lossy).collect::<Vec<_>>();
                groups.join(&mark.to_string())
            }
        };
        format!("{}{value}{}", self.before, self.after)
    }
}

/// A worded number and how visible it is. It counts up when it first appears and counts on from where it
/// is when it changes. With a new unit there is no way between the two (999 million do not lead to
/// 1.2 billion), so the new one fades in as it is.
pub fn number(id: &str, text: &str, window: &mut Window, cx: &mut App) -> (String, f32) {
    let Some(number) = Number::parse(text) else { return (text.to_owned(), 1.) };
    let unit = SharedString::from(format!("{id}{}{}", number.before, number.after));
    let seen = window.use_keyed_state(key(SharedString::from(id.to_owned()), "unit"), cx, |_, _| (unit.clone(), None));
    let (first, mark) = seen.read(cx).clone();
    let mark = if let Form::Thousands(mark) = number.form { Some(mark) } else { mark };
    if seen.read(cx).1 != mark {
        seen.update(cx, |seen, _| seen.1 = mark);
    }
    let on = enter(key(unit.clone(), "unit"), CALM, window, cx);
    let value = ease(key(unit.clone(), "value"), number.value, LONG, window, cx);
    if first == unit {
        let value = value * enter(key(SharedString::from(id.to_owned()), "count"), LONG, window, cx);
        (if value == number.value { text.to_owned() } else { number.show(value, mark) }, 1.)
    } else {
        // From now on the unit is an old one; going back to the first fades as well.
        seen.update(cx, |seen, _| seen.0 = SharedString::default());
        (if value == number.value { text.to_owned() } else { number.show(value, mark) }, 0.3 + 0.7 * on)
    }
}

/// A length or amount that starts at zero and eases to every later target.
pub fn grow(id: impl Into<ElementId>, target: f32, window: &mut Window, cx: &mut App) -> f32 {
    let id = id.into();
    enter(key(id.clone(), "grow"), LONG, window, cx) * ease(key(id, "value"), target, LONG, window, cx)
}

/// The places of the parts of the window, as laid out and not as they glide.
pub type Places = Rc<RefCell<HashMap<SharedString, Bounds<Pixels>>>>;

/// Notes where its parent is.
pub fn place<N: Into<SharedString>>(places: &Places, name: N) -> impl IntoElement + use<N> {
    let (places, name) = (places.clone(), name.into());
    canvas(
        move |bounds, _, _| {
            places.borrow_mut().insert(name, bounds);
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset_0()
}

/// A length that glides to its new value, but follows the edge of the window at once.
pub fn settle(
    id: (ElementId, SharedString),
    target: Pixels,
    glides: bool,
    window: &mut Window,
    cx: &mut App,
) -> Pixels {
    let size = window.viewport_size();
    let seen = window
        .use_keyed_state((id.0.clone(), SharedString::from(format!("{}-window", id.1))), cx, |_, _| Cell::new(size));
    let still = seen.read(cx).replace(size) == size;
    spring(id, target, smooth().with_travel(still && glides), window, cx)
}

/// Glides to its new place when something around it comes, goes or moves.
pub struct Settle {
    name: SharedString,
    child: AnyElement,
    places: Places,
    /// What it stands on: scrolls and moves with it.
    ground: &'static str,
    jumps: bool,
}

impl Settle {
    /// Notes its place in `places`, where `ground` has to be noted before.
    pub fn new(name: impl Into<SharedString>, ground: &'static str, places: &Places, child: impl IntoElement) -> Self {
        Self { name: name.into(), child: child.into_any_element(), places: places.clone(), ground, jumps: false }
    }

    /// Is at its new place at once.
    pub fn jumps(mut self, jumps: bool) -> Self {
        self.jumps = jumps;
        self
    }
}

impl Element for Settle {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.name.clone().into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let ground = {
            let mut places = self.places.borrow_mut();
            places.insert(self.name.clone(), bounds);
            places.get(self.ground).map_or(Point::default(), |b| b.origin)
        };
        let to = bounds.origin - ground;
        let x = settle(key("place", "x"), to.x, !self.jumps, window, cx);
        let y = settle(key("place", "y"), to.y, !self.jumps, window, cx);
        window.with_element_offset(point(x - to.x, y - to.y), |window| self.child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

#[derive(Default)]
struct Marks {
    host: Bounds<Pixels>,
    items: Vec<Bounds<Pixels>>,
    aim: Option<(usize, Bounds<Pixels>)>,
}

/// A background that glides to the chosen item of a group. The group is `relative` and holds
/// `host` first; every item is `relative` and holds its `mark`.
pub struct Slide {
    marks: Rc<RefCell<Marks>>,
    pub at: Option<Bounds<Pixels>>,
}

impl Slide {
    pub fn new(
        id: impl Into<ElementId>,
        count: usize,
        chosen: Option<usize>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let id = id.into();
        let marks = window.use_keyed_state(key(id.clone(), "marks").0, cx, |_, _| Rc::<RefCell<Marks>>::default());
        let marks = marks.read(cx).clone();
        marks.borrow_mut().items.truncate(count);
        // The places are those of the last frame; `mark` asks for another one when they change.
        let aim = chosen.and_then(|i| Some((i, *marks.borrow().items.get(i)?))).filter(|(_, b)| !b.is_empty());
        let before = std::mem::replace(&mut marks.borrow_mut().aim, aim);
        let at = aim.map(|(index, b)| {
            // The same item in a new place is a new layout, not a new choice.
            let travel = before.is_none_or(|(i, old)| i != index || old == b);
            let policy = smooth().with_travel(travel);
            let mut part = |channel, v: Pixels| spring(key(id.clone(), channel), v, policy, window, cx);
            Bounds::new(
                point(part("x", b.origin.x), part("y", b.origin.y)),
                size(part("w", b.size.width), part("h", b.size.height)),
            )
        });
        Self { marks, at }
    }

    /// `rest` fills the places of all items, below the one that glides.
    pub fn host(&self, color: u32, rest: u32, radius: Pixels) -> impl IntoElement + use<> {
        let (marks, at) = (self.marks.clone(), self.at);
        canvas(
            {
                let marks = marks.clone();
                move |bounds, _, _| marks.borrow_mut().host = bounds
            },
            move |bounds, (), window, _| {
                for place in marks.borrow().items.iter().filter(|_| rest != 0) {
                    let place = Bounds::new(bounds.origin + place.origin, place.size);
                    window.paint_quad(fill(place, rgba(rest)).corner_radii(Corners::all(radius)));
                }
                if let Some(at) = at {
                    let place = Bounds::new(bounds.origin + at.origin, at.size);
                    window.paint_quad(fill(place, rgb(color)).corner_radii(Corners::all(radius)));
                }
            },
        )
        .absolute()
        .inset_0()
    }

    /// A line along the foot of the chosen item, `inset` from its sides.
    pub fn line(&self, color: u32, opacity: f32, inset: Pixels) -> impl IntoElement + use<> {
        let (marks, at) = (self.marks.clone(), self.at);
        canvas(
            move |bounds, _, _| marks.borrow_mut().host = bounds,
            move |bounds, (), window, _| {
                if let Some(at) = at {
                    let foot = bounds.origin + at.origin + point(inset, at.size.height - px(2.));
                    let line = Bounds::new(foot, size(at.size.width - inset * 2., px(2.)));
                    let color = Rgba { a: opacity, ..rgb(color) };
                    window.paint_quad(fill(line, color).corner_radii(Corners::all(px(1.))));
                }
            },
        )
        .absolute()
        .inset_0()
    }

    pub fn mark(&self, index: usize) -> impl IntoElement + use<> {
        let marks = self.marks.clone();
        canvas(
            move |bounds, window, _| {
                let marks = &mut *marks.borrow_mut();
                let place = Bounds::new(bounds.origin - marks.host.origin, bounds.size);
                if marks.items.len() <= index {
                    marks.items.resize(index + 1, Bounds::default());
                }
                let moved = place.origin - marks.items[index].origin;
                let grown = place.size - marks.items[index].size;
                // Scrolling moves both by the same amount, give or take a rounded pixel.
                if [moved.x, moved.y, grown.width, grown.height].iter().any(|d| d.abs() > px(1.)) {
                    marks.items[index] = place;
                    window.request_animation_frame();
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset(px(-1.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_keeps_the_form_of_its_text() {
        let show = |text, value| Number::parse(text).map(|n| n.show(value, None));
        assert_eq!(show("3,1 milyar", 1.57).as_deref(), Some("1,6 milyar"));
        assert_eq!(show("11.3B", 0.).as_deref(), Some("0.0B"));
        assert_eq!(show("¥53.2億", 7.).as_deref(), Some("¥7.0億"));
        assert_eq!(show("375 milyon", 188.2).as_deref(), Some("188 milyon"));
        assert_eq!(show("$60,76", 3.146).as_deref(), Some("$3,15"));
        assert_eq!(show("$1.831", 1204.).as_deref(), Some("$1.204"));
        assert_eq!(show("$1.831", 7.).as_deref(), Some("$7"));
        assert_eq!(Number::parse("$251").unwrap().show(1327., Some('.')), "$1.327");
        assert_eq!(Number::parse("1,234,567").map(|n| n.value), Some(1_234_567.));
    }

    #[test]
    fn other_texts_are_not_numbers() {
        for text in ["15:00", "4/7", "5 sa 51 dk", "–", "", "1.2.3", "1.234,5", "+808 −456"] {
            assert_eq!(Number::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_wave_starts_in_order_and_ends_together() {
        assert_eq!(stagger(0., 0.), 0.);
        assert!(stagger(0.3, 0.) > stagger(0.3, 0.5));
        assert_eq!(stagger(0.3, 1.), 0.);
        assert_eq!((stagger(1., 0.), stagger(1., 1.)), (1., 1.));
    }

    #[test]
    fn two_texts_never_share_their_place() {
        for t in [0., 0.2, 0.5, 0.7, 1.] {
            let (old, new) = swap(t);
            assert!(old == 0. || new == 0., "{t}");
        }
        assert_eq!((swap(0.), swap(1.)), ((1., 0.), (0., 1.)));
    }
}
