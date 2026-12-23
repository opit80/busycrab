//! The preview of every state of the card: which one is shown, what moves in it, and what the user
//! changes for that state alone. How it looks is in pages/preview.rs.
use crate::film::{self, Film, Small};
use crate::model::{Field, Panel, State};
use crate::view::{Busycrab, Reset, art_path, now};
use gpui::{App, Bounds, Context, Entity, Pixels, RenderImage, Task, Window, prelude::*};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// The state to show while there is no card.
const FIRST: &str = "coding";
/// Of the small pictures, in pixels of the window.
pub const SMALL: f32 = 34.;
/// So many small pictures keep their frames; the others are read again.
const KEPT: usize = 4;

/// One group of settings.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Facet {
    #[default]
    Words,
    Parts,
    Picture,
}

pub struct States {
    /// The state on show.
    pub id: String,
    /// The user has picked it or begun to change it, so it stays. Until then it goes with the card.
    pub picked: bool,
    /// Where the words come from: -1 for a state further up in the list, 1 for one further down.
    pub way: f32,
    pub facet: Facet,
    /// Which of its lines is on show.
    pub line: usize,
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

impl States {
    pub fn new(live: &Entity<Film>, cx: &mut Context<Busycrab>) -> Self {
        Self {
            id: String::new(),
            picked: false,
            way: 1.,
            facet: Facet::default(),
            line: 0,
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
    pub fn state(&self) -> Option<&State> {
        self.panel.as_ref()?.state(&self.states.id)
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
        if id != self.states.id {
            self.turn_to(id, window, cx);
        } else if let (Some(old), Some(new)) = (old.as_ref().and_then(|p| p.state(&id)), panel.state(&id))
            && old.lines != new.lines
        {
            let changed = std::mem::take(&mut self.states.changed);
            self.states.line = follow(&old.lines, &new.lines, self.states.line, changed);
        }
        self.load(window, cx);
    }

    /// The user picks a state; from now on it stays.
    pub fn pick(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.states.picked = true;
        if self.states.id != id && self.panel.as_ref().is_some_and(|p| p.state(id).is_some()) {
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
        self.states.changed = false;
        self.states.flight = None;
        if self.armed(Reset::State).is_some() {
            self.disarm(cx);
        }
        self.step(0, cx);
        let fields = self.state().map(|s| fields(s).map(Field::clone));
        for field in fields.into_iter().flatten() {
            self.edit_field(&field, window, cx);
        }
        cx.notify();
    }

    /// Shows this line, and the next one after the full time.
    pub fn step(&mut self, line: usize, cx: &mut Context<Self>) {
        self.states.line = line;
        self.states.turning = None;
        self.animate_states(cx);
        cx.notify();
    }

    /// The user has begun to change the state on show.
    pub fn keep_state(&mut self) {
        self.states.picked = true;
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
        if lines < 2 || rotate == 0 {
            self.states.turning = None;
        } else if self.states.turning.is_none() {
            self.states.turning = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(rotate)).await;
                    let next = this.update(cx, |this, cx| {
                        let count = this.state().map_or(1, |s| s.lines.len().max(1));
                        this.states.line = (this.states.line + 1) % count;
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
/// was on show, else the one in its place.
fn follow(old: &[String], new: &[String], at: usize, changed: bool) -> usize {
    let added = new.iter().position(|line| !old.contains(line)).filter(|_| changed);
    let same = || old.get(at).filter(|line| new.get(at) != Some(line)).and_then(|l| new.iter().position(|n| n == l));
    added.or_else(same).unwrap_or(at).min(new.len().saturating_sub(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_on_show_follows_the_change() {
        let lines = |text: &str| text.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        let go = |old, new, at, changed| follow(&lines(old), &lines(new), at, changed);
        assert_eq!(go("a b", "a c b", 0, true), 1, "what was switched on is seen at once");
        assert_eq!(go("a b", "a c", 0, false), 0, "a number that has grown is no reason to turn");
        assert_eq!(go("a b c", "b c", 1, true), 0, "the same text in its new place");
        assert_eq!(go("p a p b", "p a p c", 2, false), 2);
        assert_eq!((go("a b c", "a", 2, true), go("a", "", 0, true)), (0, 0));
    }
}
