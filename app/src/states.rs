//! The preview of every state of the card: which one is shown, what moves in it, and what the user
//! changes for that state alone. How it looks is in pages/preview.rs.
use crate::film::{self, Film, Small};
use crate::model::{Field, Panel, State};
use crate::view::{Busycrab, Reset, art_path, now};
use gpui::{App, Bounds, Context, Entity, Pixels, Point, RenderImage, Task, Window, prelude::*, px};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The state to show while there is no card.
const FIRST: &str = "coding";
/// Of the small pictures, in pixels of the window.
pub const SMALL: f32 = 34.;
/// So many small pictures keep their frames; the others are read again.
const KEPT: usize = 4;

/// One group of settings.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Facet {
    Words,
    /// The same switches as for every state.
    #[default]
    Parts,
    Picture,
}

pub struct States {
    /// The settings are for one state alone, not for every state.
    one: bool,
    /// The state on show, or the one that comes with `one`.
    pub id: String,
    /// The user has picked it or begun to change it, so it stays. Until then it goes with the card.
    pub picked: bool,
    /// Where the words come from: -1 for a state further up in the list, 1 for one further down.
    pub way: f32,
    pub facet: Facet,
    /// Which of its lines is on show.
    pub line: usize,
    /// Where that line has come from: 1 from the right, -1 from the left.
    pub toward: f32,
    /// Goes up each time a line opens because the user has switched it on.
    pub opened: usize,
    opened_at: Instant,
    swipe: Option<Swipe>,
    wheel: Wheel,
    turning: Option<Task<()>>,
    pub film: Entity<Film>,
    /// The first frames of all small pictures, under their path.
    pub stills: HashMap<String, Arc<RenderImage>>,
    loading: Option<Task<()>>,
    /// Those that move or have just moved; the last used one is the last.
    small: Vec<(String, Entity<Small>)>,
    /// The small picture under the pointer: the control and the path.
    hovered: Option<(String, String)>,
    /// The pointer is over the settings.
    over: bool,
    /// What was chosen and is not in state.json yet: `state:<id>:art` and the like.
    held: HashMap<String, String>,
    /// Where the picture of the state on show comes from, after a click on it elsewhere.
    pub flight: Option<Bounds<Pixels>>,
    /// The placeholders go into the text, not into the own line.
    pub aim: bool,
    /// The next change of the lines is one the user made.
    changed: bool,
    /// When the window was opened, for a timer without a card.
    born: i64,
}

/// The line follows the pointer sideways.
struct Swipe {
    from: Pixels,
    by: Pixels,
}

/// Turns of the wheel and ways of two fingers that are not a whole step yet.
struct Wheel {
    way: f32,
    last: Instant,
    /// When it last led to another line.
    turned: Instant,
}

/// So far the pointer has to pull a line, and two fingers have to go, to reach the next one.
const PULL: Pixels = px(36.);
const ROLL: f32 = 30.;
/// Two fingers send events for a while after they have left; those belong to the same step.
const ROLLS_ON: Duration = Duration::from_millis(90);
const ROLLED_OUT: Duration = Duration::from_millis(700);

/// So long a line that has just opened is lit.
const NEWS: Duration = Duration::from_secs(2);

impl States {
    pub fn new(live: &Entity<Film>, cx: &mut Context<Busycrab>) -> Self {
        let start = cx.background_executor().now();
        Self {
            one: false,
            id: String::new(),
            picked: false,
            way: 1.,
            facet: Facet::default(),
            line: 0,
            toward: 1.,
            opened: 0,
            opened_at: start,
            swipe: None,
            wheel: Wheel { way: 0., last: start, turned: start },
            turning: None,
            film: cx.new(|cx| Film::beside(live.clone(), cx)),
            stills: HashMap::new(),
            loading: None,
            small: Vec::new(),
            hovered: None,
            over: false,
            held: HashMap::new(),
            flight: None,
            aim: false,
            changed: false,
            born: now(),
        }
    }

    pub fn small(&self, art: &str) -> Option<&Entity<Small>> {
        self.small.iter().find(|(path, _)| path == art).map(|(_, small)| small)
    }

    pub fn settle(&mut self) {
        self.held.clear();
    }

    /// What changes from here on, the card did by itself.
    pub fn rest(&mut self) {
        self.changed = false;
    }

    /// Is the user busy with the state on show? Then the card does not take it away.
    fn busy(&self) -> bool {
        self.picked || self.over
    }

    /// Puts what the service has not answered yet over what it says.
    pub fn hold(&self, panel: &mut Panel) {
        let preview = &mut panel.preview;
        for state in &mut preview.states {
            let held = |what: &str| self.held.get(&format!("state:{}:{what}", state.id)).cloned();
            if let Some(picture) = held("art") {
                // In a costume or a light of its own the file has another name, which only the service knows.
                let plain = state.costume == "general" && state.background == "general";
                if let Some(art) = preview.pictures.iter().find(|p| p.id == picture && plain).map(|p| p.art.clone()) {
                    state.art = art;
                }
                state.picture = picture;
            }
            state.costume = held("costume").unwrap_or(std::mem::take(&mut state.costume));
            state.background = held("background").unwrap_or(std::mem::take(&mut state.background));
            state.custom &= held("custom").is_none();
        }
    }
}

/// The two texts of a state.
pub fn fields(state: &State) -> [&Field; 2] {
    [&state.text, &state.own_line]
}

/// A state's text can also be changed on the page of the animations: the id of the other field.
pub fn other(id: &str) -> String {
    id.strip_prefix("text:").map_or_else(|| format!("text:{id}"), str::to_owned)
}

impl Busycrab {
    /// Are the settings for one state alone? An older service has no others here.
    pub fn alone(&self) -> bool {
        self.states.one || self.panel.as_ref().is_none_or(|p| p.preview.general.is_none())
    }

    /// The one on show.
    pub fn state(&self) -> Option<&State> {
        let panel = self.panel.as_ref()?;
        if self.alone() { panel.state(&self.states.id) } else { panel.preview.general.as_ref() }
    }

    /// Counts the lines the user has switched on, for as long as the newest is still news; else 0.
    pub fn just_opened(&self, cx: &App) -> usize {
        let since = cx.background_executor().now().duration_since(self.states.opened_at);
        if since < NEWS { self.states.opened } else { 0 }
    }

    /// Settings for every state, or for one alone.
    pub fn scope(&mut self, one: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.alone() != one {
            self.states.one = one;
            self.states.way = if one { 1. } else { -1. };
            self.turned(window, cx);
            self.animate(cx);
        }
    }

    /// Is the preview on the page in front?
    pub fn previews(&self) -> bool {
        self.layout.at(self.page.name()).any(|b| b.id == "preview") && self.state().is_some()
    }

    /// The state of this text can be seen in the preview, wherever that is.
    pub fn has_preview(&self, state: &str) -> bool {
        let there = self.layout.block("preview").and_then(|b| crate::Page::parse(&b.place));
        there.is_some_and(|page| self.layout.shown().any(|p| p == page))
            && self.panel.as_ref().is_some_and(|p| p.state(state).is_some())
    }

    /// After news from the service.
    pub fn renew_states(&mut self, old: Option<Panel>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = &self.panel else { return };
        if panel.preview.states.is_empty() {
            return;
        }
        let there = |id: &str| panel.state(id).map(|s| s.id.clone());
        let current = panel.preview.current.as_deref().filter(|_| !self.states.busy()).and_then(there);
        let first = || panel.preview.states[0].id.clone();
        let id = current.or(there(&self.states.id)).or(there(FIRST)).unwrap_or_else(first);
        let alone = self.alone();
        if id != self.states.id && alone {
            self.turn_to(id, window, cx);
            return self.load(window, cx);
        }
        self.states.id = id;
        let find =
            |panel: &Panel| if alone { panel.state(&self.states.id).cloned() } else { panel.preview.general.clone() };
        if let (Some(old), Some(new)) = (old.as_ref().and_then(find), find(panel))
            && old.lines != new.lines
        {
            let changed = std::mem::take(&mut self.states.changed);
            let (line, added) = follow(&old.lines, &new.lines, self.states.line, changed);
            if added {
                // It has its full time from now on.
                self.step(line, cx);
                self.states.opened += 1;
                self.states.opened_at = cx.background_executor().now();
            }
            self.states.line = line;
        }
        self.load(window, cx);
    }

    /// The user picks a state; from now on it stays.
    pub fn pick(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.states.picked = true;
        if (self.states.id != id || !self.alone()) && self.panel.as_ref().is_some_and(|p| p.state(id).is_some()) {
            self.turn_to(id.to_owned(), window, cx);
            self.animate(cx);
        }
    }

    /// A click on the picture of a state: it goes to the preview.
    pub fn preview_from(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.arrange.places.borrow().get(&*format!("film-{id}")).copied();
        let film = self.find(id).and_then(|e| e.film.clone());
        self.preview(id, window, cx);
        if let Some(film) = film.filter(|_| self.states.id == id && from.is_some()) {
            let art = self.state().and_then(|s| art_path(&s.art));
            if !art.is_some_and(|art| self.states.film.read(cx).ready(&art)) {
                self.states.film.update(cx, |mine, cx| mine.take(&film, cx));
            }
            self.states.flight = from;
            self.animate(cx);
        }
    }

    /// Opens the page with the preview at this state.
    fn preview(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let page = self.layout.block("preview").and_then(|b| crate::Page::parse(&b.place));
        let Some(page) = page.filter(|_| self.has_preview(id)) else { return };
        self.open(page, window, cx);
        self.pick(id, window, cx);
        self.arrange.followed = Some("preview".into());
        self.arrange.follow.set(true);
    }

    fn turn_to(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = &self.panel else { return };
        let place = |id: &str| panel.preview.states.iter().position(|s| s.id == id);
        self.states.way = if place(&id) < place(&self.states.id) { -1. } else { 1. };
        self.states.id = id;
        self.states.one = true;
        self.turned(window, cx);
    }

    /// Another state is on show.
    fn turned(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.states.changed = false;
        self.states.flight = None;
        self.states.swipe = None;
        if self.armed(Reset::State).is_some() {
            self.disarm(cx);
        }
        self.step(0, cx);
        let fields = self.state().map(|s| fields(s).map(Field::clone));
        for field in fields.into_iter().flatten().filter(|f| !f.id.is_empty()) {
            self.edit_field(&field, window, cx);
        }
        cx.notify();
    }

    /// Shows this line, and the next one after the full time.
    pub fn step(&mut self, line: usize, cx: &mut Context<Self>) {
        self.states.toward = if line < self.states.line { -1. } else { 1. };
        self.states.line = line;
        self.states.turning = None;
        self.animate_states(cx);
        cx.notify();
    }

    /// The next line, or the one before; the last one leads to the first.
    pub fn turn_page(&mut self, next: bool, cx: &mut Context<Self>) {
        let count = self.state().map_or(0, |s| s.lines.len());
        if count > 1 {
            self.step((self.states.line + if next { 1 } else { count - 1 }) % count, cx);
            self.states.toward = if next { 1. } else { -1. };
        }
    }

    /// The button went down on the card.
    pub fn grab_line(&mut self, x: Pixels, cx: &mut Context<Self>) {
        if self.state().is_some_and(|s| s.lines.len() > 1) {
            self.states.swipe = Some(Swipe { from: x, by: px(0.) });
            // It does not turn by itself while it is held.
            self.states.turning = None;
            cx.notify();
        }
    }

    pub fn pull_line(&mut self, x: Pixels, cx: &mut Context<Self>) {
        if let Some(swipe) = &mut self.states.swipe {
            swipe.by = x - swipe.from;
            cx.notify();
        }
    }

    pub fn drop_line(&mut self, cx: &mut Context<Self>) {
        let Some(swipe) = self.states.swipe.take() else { return };
        if swipe.by.abs() >= PULL {
            self.turn_page(swipe.by < px(0.), cx);
        } else {
            self.animate_states(cx);
        }
        cx.notify();
    }

    /// How far the line is pulled aside; `None` while nobody holds it.
    pub fn pulled(&self) -> Option<Pixels> {
        self.states.swipe.as_ref().map(|s| s.by)
    }

    /// The wheel or two fingers over the card. `upright`: turning the wheel counts too. Says whether that
    /// was meant for the lines.
    pub fn roll_lines(&mut self, by: Point<Pixels>, upright: bool, cx: &mut Context<Self>) -> bool {
        let sideways = by.x.abs() > by.y.abs();
        if !(sideways || upright) || self.state().is_none_or(|s| s.lines.len() < 2) {
            return false;
        }
        let now = cx.background_executor().now();
        let wheel = &mut self.states.wheel;
        let pause = now.duration_since(std::mem::replace(&mut wheel.last, now));
        if pause < ROLLS_ON && now.duration_since(wheel.turned) < ROLLED_OUT {
            return true;
        }
        if pause > ROLLED_OUT {
            wheel.way = 0.;
        }
        wheel.way += f32::from(if sideways { by.x } else { by.y });
        if wheel.way.abs() >= ROLL {
            let next = wheel.way < 0.;
            (wheel.way, wheel.turned) = (0., now);
            self.turn_page(next, cx);
        }
        true
    }

    /// The user has begun to change the state on show.
    pub fn keep_state(&mut self) {
        self.states.picked |= self.alone();
        self.states.changed = true;
    }

    /// `what`: `art`, `costume` or `background`.
    pub fn choose(&mut self, what: &str, value: &str, cx: &mut Context<Self>) {
        self.keep_state();
        let key = format!("state:{}:{what}", self.states.id);
        let command = format!("{key}:{value}");
        self.states.held.insert(key, value.to_owned());
        if let Some(panel) = &mut self.panel {
            self.states.hold(panel);
        }
        self.sent(command, cx);
    }

    pub fn reset_state(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.states.id.clone();
        self.keep_state();
        for (what, value) in [("art", &*id), ("costume", "general"), ("background", "general"), ("custom", "")] {
            self.states.held.insert(format!("state:{id}:{what}"), value.to_owned());
        }
        for field in [format!("text:{id}"), format!("state:{id}:ownLine")] {
            self.clear(&field, window, cx);
        }
        if let Some(panel) = &mut self.panel {
            self.states.hold(panel);
        }
        self.sent(format!("state:{id}:reset"), cx);
    }

    pub fn over_state(&mut self, over: bool) {
        self.states.over = over;
    }

    /// `control`: more than one of them can show the same picture.
    pub fn hover_small(&mut self, control: &str, art: &str, on: bool, cx: &mut Context<Self>) {
        if on {
            self.states.hovered = Some((control.to_owned(), art.to_owned()));
        } else if self.states.hovered.as_ref().is_some_and(|(id, _)| id == control) {
            self.states.hovered = None;
        }
        self.animate_states(cx);
        cx.notify();
    }

    pub fn is_hovered(&self, control: &str) -> bool {
        self.states.hovered.as_ref().is_some_and(|(id, _)| id == control)
    }

    /// What the card will say with the text in this field, as far as that is known before the service has
    /// answered: placeholders are not.
    pub fn typed(&self, field: &Field, cx: &App) -> Option<String> {
        let text = self.find(&field.id)?.input.read(cx).value().trim().to_owned();
        let known = |text: &str| !text.contains('{');
        let news = text != field.value && known(&text);
        news.then(|| if text.is_empty() { field.hint.clone() } else { text }).filter(|text| known(text))
    }

    /// Since when the timer of the preview runs.
    pub fn since(&self) -> i64 {
        self.panel.as_ref().map(|p| p.start).filter(|start| *start > 0).unwrap_or(self.states.born)
    }

    /// Runs exactly what can be seen.
    pub fn animate_states(&mut self, cx: &mut Context<Self>) {
        let on = self.previews() && !self.arrange.on && self.visible;
        if !on {
            self.states.hovered = None;
            self.states.over = false;
        }
        let state = self.state().filter(|_| on);
        let (art, lines) = state.map(|s| (s.art.clone(), s.lines.len())).unwrap_or_default();
        let rotate = self.panel.as_ref().map_or(0, |p| p.preview.rotate);
        if lines < 2 || rotate == 0 || self.states.swipe.is_some() {
            self.states.turning = None;
        } else if self.states.turning.is_none() {
            self.states.turning = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(rotate)).await;
                    let next = this.update(cx, |this, cx| {
                        let count = this.state().map_or(1, |s| s.lines.len().max(1));
                        this.states.line = (this.states.line + 1) % count;
                        this.states.toward = 1.;
                        cx.notify();
                    });
                    if next.is_err() {
                        return;
                    }
                }
            }));
        }
        let seen = on && self.active;
        if let Some(path) = art_path(&art) {
            self.states.film.update(cx, |film, cx| {
                film.show(path, cx);
                film.pair(true, cx);
            });
        }
        self.states.film.update(cx, |film, cx| film.play(seen, cx));

        let hovered = self.states.hovered.as_ref().map(|(_, art)| art.clone());
        let moving = [Some(art), hovered].into_iter().flatten().filter(|art| self.states.stills.contains_key(art));
        let moving = moving.collect::<Vec<_>>();
        for art in &moving {
            let small = match self.states.small.iter().position(|(path, _)| path == art) {
                Some(i) => self.states.small.remove(i).1,
                None => {
                    let side = self.states.stills[art].size(0).width.0 as u32;
                    let Some(path) = art_path(art) else { continue };
                    cx.new(|cx| Small::new(path, side, cx))
                }
            };
            self.states.small.push((art.clone(), small));
        }
        let old = self.states.small.len().saturating_sub(KEPT);
        self.states.small.drain(..old);
        for (art, small) in &self.states.small {
            let on = seen && moving.contains(art);
            small.update(cx, |small, cx| small.play(on, cx));
        }
    }

    /// Reads the first frames of the pictures that are new.
    fn load(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(preview) = self.panel.as_ref().map(|p| &p.preview) else { return };
        let arts = preview.states.iter().map(|s| &s.art).chain(preview.pictures.iter().map(|p| &p.art));
        let arts = arts.filter(|a| !a.is_empty()).cloned().collect::<HashSet<_>>();
        let new = arts.iter().filter(|art| !self.states.stills.contains_key(*art));
        let new = new.filter_map(|art| Some((art.clone(), art_path(art)?))).collect::<Vec<_>>();
        if new.is_empty() {
            return;
        }
        let side = (SMALL * window.scale_factor()).round() as u32;
        self.states.loading = Some(cx.spawn(async move |this, cx| {
            let read = cx.background_spawn(async move {
                let first = |(art, path): (String, PathBuf)| Some((art, film::frames(&path, side, 1).pop()?.0));
                new.into_iter().filter_map(first).collect::<Vec<_>>()
            });
            let read = read.await;
            this.update(cx, |this, cx| {
                let states = &mut this.states;
                states.stills.extend(read);
                // Those of another season or costume are gone.
                for (_, picture) in states.stills.extract_if(|art, _| !arts.contains(art)).collect::<Vec<_>>() {
                    cx.drop_image(picture, None);
                }
                this.animate_states(cx);
                cx.notify();
            })
            .ok();
        }));
    }
}

/// Which line to show after the lines have changed: the one the user has just added, else the one that
/// was on show, else the one in its place. Says whether it is a new one.
fn follow(old: &[String], new: &[String], at: usize, changed: bool) -> (usize, bool) {
    let added = new.iter().position(|line| !old.contains(line)).filter(|_| changed);
    let same = || old.get(at).filter(|line| new.get(at) != Some(line)).and_then(|l| new.iter().position(|n| n == l));
    (added.or_else(same).unwrap_or(at).min(new.len().saturating_sub(1)), added.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_on_show_follows_the_change() {
        let lines = |text: &str| text.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        let go = |old, new, at, changed| follow(&lines(old), &lines(new), at, changed).0;
        assert_eq!(go("a b", "a c b", 0, true), 1, "what was switched on is seen at once");
        assert_eq!(go("a b", "a c", 0, false), 0, "a number that has grown is no reason to turn");
        assert_eq!(go("a b c", "b c", 1, true), 0, "the same text in its new place");
        assert_eq!(go("p a p b", "p a p c", 2, false), 2);
        assert_eq!((go("a b c", "a", 2, true), go("a", "", 0, true)), (0, 0));
    }
}
