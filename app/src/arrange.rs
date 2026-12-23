//! Arranging the window: what is in the hand, where it would go, and what the keys do. How it looks is
//! in blocks.rs. Pages and blocks have different ids, so an id alone says what is moved.
use crate::Page;
use crate::layout::{HIDDEN, SIDE, index_at};
use crate::model::Layout;
use crate::motion::Places;
use crate::view::Busycrab;
use gpui::{Bounds, Context, FocusHandle, KeyDownEvent, Pixels, Point, ScrollHandle, Task, Window, point, px};
use std::cell::Cell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// A press that moves less than this is a click.
const SLIP: f32 = 4.;
/// How long something has to be over a tab before its page opens.
pub const OPENS: Duration = Duration::from_millis(420);
/// This close to the end of a page it scrolls, and this fast at most, in pixels per second.
const EDGE: f32 = 56.;
const SPEED: f32 = 900.;

#[derive(Default)]
pub struct Arrange {
    pub on: bool,
    pub hand: Option<Hand>,
    /// Blocks under their id, tabs and hidden things under `tab(id)` and `chip(id)`.
    pub places: Places,
    pub focus: HashMap<String, FocusHandle>,
    /// Moved with the keyboard; brought into view once it has its place.
    pub follow: Cell<bool>,
    pub followed: Option<String>,
    /// Where something stood before it was hidden.
    homes: HashMap<String, (String, usize)>,
    hands: usize,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Phase {
    /// The button is down, nothing has moved yet.
    Pressed,
    Held,
    /// On its way from where it was let go to its place.
    Landing,
}

pub struct Hand {
    pub id: String,
    pub number: usize,
    pub phase: Phase,
    /// The arrangement without this move.
    before: Layout,
    start: Point<Pixels>,
    pub pointer: Point<Pixels>,
    /// Where on the thing the pointer has it, from 0 to 1.
    pub at: Point<f32>,
    pub from: Bounds<Pixels>,
    /// As small as the entries of the tray: over the tray and on the way through a tab.
    pub small: bool,
    /// The page whose tab it waits on.
    waits: Option<(Page, Option<Task<()>>)>,
    /// Drawn once at its start.
    pub drawn: Cell<bool>,
    /// Frames without a place to land on.
    pub lost: Cell<u8>,
    scrolled: Option<Instant>,
}

pub fn tab(id: &str) -> String {
    format!("tab-{id}")
}

pub fn chip(id: &str) -> String {
    format!("chip-{id}")
}

enum Spot {
    Nowhere,
    Tray,
    Tab(Page),
    /// Beside the tabs.
    Tabs,
    Column,
    Page,
}

impl Busycrab {
    pub fn held(&self) -> Option<&Hand> {
        self.arrange.hand.as_ref().filter(|h| h.phase != Phase::Pressed)
    }

    pub fn arrange(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.arrange.on == on || on && self.panel.is_none() {
            return;
        }
        self.commit_all(window, cx);
        self.let_go(false, window, cx);
        self.arrange.hand = None;
        self.arrange.homes.clear();
        self.arrange.on = on;
        self.disarm(cx);
        self.rest(cx);
        let ids = self.layout.pages.iter().map(|t| &t.id).chain(self.layout.blocks.iter().map(|b| &b.id));
        for id in ids {
            self.arrange.focus.entry(id.clone()).or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true));
        }
        cx.notify();
    }

    /// Takes over what was changed: shown at once, sent once.
    fn arranged(&mut self, before: &Layout, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        if self.layout.same(before) {
            return;
        }
        self.layout.custom = !self.layout.same(&Layout::standard());
        let command = self.layout.command();
        self.hold_layout(command, cx);
        self.stay_on_a_page(window, cx);
    }

    /// The page in front may have been hidden: its neighbour takes over.
    pub fn stay_on_a_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pages = self.layout.shown().collect::<Vec<_>>();
        if !pages.contains(&self.page) {
            self.open(pages.first().copied().unwrap_or_default(), window, cx);
        }
    }

    pub fn restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.let_go(false, window, cx);
        let standard = Layout::standard();
        self.layout.follow(&standard);
        self.hold_layout("layout-reset".into(), cx);
        self.stay_on_a_page(window, cx);
        cx.notify();
    }

    /// Its frame on the screen, wherever it stands.
    fn seen(&self, id: &str) -> Option<Bounds<Pixels>> {
        let places = self.arrange.places.borrow();
        let hidden = match self.layout.tab(id) {
            Some(tab) => !tab.shown,
            None => self.layout.block(id)?.place == HIDDEN,
        };
        let name = match (hidden, Page::parse(id).is_some()) {
            (true, _) => chip(id),
            (false, true) => tab(id),
            (false, false) => return places.get(id).map(|b| b.dilate(self.outset(id))),
        };
        places.get(&*name).copied()
    }

    /// How far the frame of a block stands out.
    pub fn outset(&self, id: &str) -> Pixels {
        if self.layout.block(id).is_some_and(|b| b.place == SIDE) { px(8.) } else { px(10.) }
    }

    fn take(&mut self, id: &str, pointer: Option<Point<Pixels>>, phase: Phase) -> bool {
        let Some(from) = self.seen(id).filter(|b| !b.is_empty()) else { return false };
        let pointer = pointer.unwrap_or(from.center());
        let part = |v: Pixels, of: Pixels| (v / of).clamp(0., 1.);
        let at = point(part(pointer.x - from.left(), from.size.width), part(pointer.y - from.top(), from.size.height));
        let small = Page::parse(id).is_some() || self.layout.block(id).is_some_and(|b| b.place == HIDDEN);
        // Of the last one.
        self.arrange.places.borrow_mut().retain(|name, _| !name.starts_with("hand"));
        self.arrange.hands += 1;
        self.arrange.hand = Some(Hand {
            id: id.into(),
            number: self.arrange.hands,
            phase,
            before: self.layout.clone(),
            start: pointer,
            pointer,
            at,
            from,
            small,
            waits: None,
            drawn: Cell::new(false),
            lost: Cell::new(0),
            scrolled: None,
        });
        true
    }

    pub fn grab(&mut self, id: &str, pointer: Point<Pixels>, cx: &mut Context<Self>) {
        self.disarm(cx);
        self.take(id, Some(pointer), Phase::Pressed);
        cx.notify();
    }

    /// `down`: the button is still held; it may have been let go where no window saw it.
    pub fn moved(&mut self, pointer: Point<Pixels>, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hand) = self.arrange.hand.as_mut().filter(|h| h.phase != Phase::Landing) else { return };
        if !down {
            return self.let_go(true, window, cx);
        }
        hand.pointer = pointer;
        let way = pointer - hand.start;
        if hand.phase == Phase::Pressed && f32::from(way.x).hypot(way.y.into()) < SLIP {
            return;
        }
        if hand.phase == Phase::Pressed {
            hand.phase = Phase::Held;
            // Escape is heard wherever the block goes.
            self.focus.focus(window, cx);
        }
        self.aim(window, cx);
        cx.notify();
    }

    fn spot(&self, pointer: Point<Pixels>, window: &Window) -> Spot {
        let places = self.arrange.places.borrow();
        let on = |name: &str| places.get(name).is_some_and(|b| b.contains(&pointer));
        if !Bounds::new(Point::default(), window.viewport_size()).contains(&pointer) {
            Spot::Nowhere
        } else if on("tray") {
            Spot::Tray
        } else if on("tabs") {
            self.layout.shown().find(|p| on(&tab(p.name()))).map_or(Spot::Tabs, Spot::Tab)
        } else if on("column") {
            Spot::Column
        } else {
            Spot::Page
        }
    }

    /// The other blocks of a place, unless one of them has not been drawn yet.
    fn others(&self, id: &str, place: &str) -> Option<Vec<Bounds<Pixels>>> {
        let places = self.arrange.places.borrow();
        self.layout.at(place).filter(|b| b.id != id).map(|b| places.get(&*b.id).copied()).collect()
    }

    /// Lets the arrangement follow the hand.
    fn aim(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hand) = self.held().filter(|h| h.phase == Phase::Held) else { return };
        let (id, pointer) = (hand.id.clone(), hand.pointer);
        let high = self.arrange.places.borrow().get("hand").map_or(hand.from.size.height, |b| b.size.height);
        let middle = pointer.y + high * (0.5 - hand.at.y);
        let mut next = hand.before.clone();
        let spot = self.spot(pointer, window);
        let is_tab = Page::parse(&id).is_some();
        let mut waits = None;
        let mut small = is_tab;
        match spot {
            Spot::Tray => {
                small |= if is_tab { next.put_tab(&id, None) } else { next.put(&id, HIDDEN, usize::MAX) };
            }
            Spot::Nowhere => {}
            _ if is_tab => {
                let places = self.arrange.places.borrow();
                let near = places.get("tabs").is_some_and(|row| pointer.y < row.bottom() + px(40.));
                if near {
                    let others = self.layout.shown().map(Page::name).filter(|name| *name != id);
                    let others = others.filter_map(|name| places.get(&*tab(name)));
                    next.put_tab(&id, Some(others.filter(|b| pointer.x > b.center().x).count()));
                }
            }
            Spot::Tab(page) if page != self.page => {
                if next.block(&id).is_some_and(|b| b.allows(page.name())) {
                    small = true;
                    waits = Some(page);
                }
                // What was made room for stays until the page is open.
                next = self.layout.clone();
            }
            Spot::Tab(_) | Spot::Tabs => {
                small = matches!(spot, Spot::Tab(_)) && next.put(&id, self.page.name(), 0);
            }
            Spot::Column | Spot::Page => {
                let (place, room) = match spot {
                    Spot::Column => (SIDE, self.column_width(window)),
                    _ => (self.page.name(), crate::ui::content_width(window)),
                };
                let here = self.layout.block(&id).is_some_and(|b| b.place == place);
                let now = here.then(|| self.layout.index(&id));
                match self.others(&id, place) {
                    Some(others) => {
                        next.put(&id, place, index_at(&others, room * 0.75, pointer, middle, now));
                    }
                    None => next = self.layout.clone(),
                }
            }
        }
        // Something out of the tray has no other size to show until it is over a place that takes it.
        small |= next.block(&id).is_some_and(|b| b.place == HIDDEN);
        self.layout = next;
        let Some(hand) = &mut self.arrange.hand else { return };
        hand.small = small;
        if hand.waits.as_ref().map(|w| w.0) != waits {
            hand.waits = waits.map(|page| {
                let opens = cx.spawn_in(window, async move |this, cx| {
                    cx.background_executor().timer(OPENS).await;
                    this.update_in(cx, |this, window, cx| {
                        this.open(page, window, cx);
                        this.aim(window, cx);
                    })
                    .ok();
                });
                (page, Some(opens))
            });
        }
        if hand.scrolled.is_none() {
            self.creep(window, cx);
        }
    }

    /// Scrolls while something is held near the end of what it is over, frame by frame.
    fn creep(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hand) = self.held().filter(|h| h.phase == Phase::Held && Page::parse(&h.id).is_none()) else { return };
        let (pointer, last) = (hand.pointer, hand.scrolled);
        let scroll = match self.spot(pointer, window) {
            Spot::Column if self.layout.block(&hand.id).is_some_and(|b| b.small) => Some(self.column_scroll.clone()),
            Spot::Page => Some(self.scroll.clone()),
            _ => None,
        };
        let now = cx.background_executor().now();
        let time = last.map_or(0., |last| now.duration_since(last).as_secs_f32().min(0.05));
        let moves = scroll.is_some_and(|scroll| push(&scroll, pointer, time));
        if let Some(hand) = &mut self.arrange.hand {
            hand.scrolled = moves.then_some(now);
        }
        if moves {
            cx.on_next_frame(window, |this, window, cx| {
                this.aim(window, cx);
                this.creep(window, cx);
            });
            cx.notify();
        }
    }

    /// The end of a drag, or of a click. `keep`: it goes where it is; otherwise back where it was.
    pub fn let_go(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hand) = self.arrange.hand.as_mut().filter(|h| h.phase != Phase::Landing) else { return };
        let (id, before, clicked) = (hand.id.clone(), hand.before.clone(), hand.phase == Phase::Pressed);
        let waits = hand.waits.take().map(|w| w.0);
        hand.phase = Phase::Landing;
        self.focus_on(&id, window, cx);
        if clicked {
            self.arrange.hand = None;
            if keep {
                self.click(&id, window, cx);
            }
            self.refresh(window, cx);
            return cx.notify();
        }
        if !keep {
            self.layout = before.clone();
        } else if let Some(page) = waits {
            // Dropped on a tab before its page opened.
            self.layout.put(&id, page.name(), 0);
            self.open(page, window, cx);
        }
        if let Some(home) = before.block(&id).filter(|_| self.layout.same(&before)) {
            // It returns; the way back may lead to another page.
            if let Some(page) = Page::parse(&home.place) {
                self.open(page, window, cx);
            }
            self.refresh(window, cx);
        } else if self.layout.same(&before) {
            self.refresh(window, cx);
        }
        self.arranged(&before, window, cx);
    }

    /// Something was pressed without being moved.
    fn click(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match (Page::parse(id), self.layout.tab(id).is_some_and(|t| t.shown)) {
            (Some(page), true) => self.open(page, window, cx),
            _ => self.show(id, window, cx),
        }
    }

    fn landing(
        &mut self,
        id: &str,
        change: impl FnOnce(&mut Layout) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.let_go(false, window, cx);
        let before = self.layout.clone();
        self.take(id, None, Phase::Landing);
        if change(&mut self.layout) {
            self.arranged(&before, window, cx);
        } else {
            self.arrange.hand = None;
        }
    }

    pub fn hide(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let is_tab = Page::parse(id).is_some();
        if !is_tab && let Some(block) = self.layout.block(id) {
            self.arrange.homes.insert(id.into(), (block.place.clone(), self.layout.index(id)));
        } else if is_tab && let Some(index) = self.layout.shown().position(|p| p.name() == id) {
            self.arrange.homes.insert(id.into(), (String::new(), index));
        }
        let change = |l: &mut Layout| if is_tab { l.put_tab(id, None) } else { l.put(id, HIDDEN, usize::MAX) };
        self.landing(id, change, window, cx);
    }

    /// Out of the tray: back where it was if that is in sight, or to the end of the page in front.
    pub fn show(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let home = self.arrange.homes.remove(id);
        if self.layout.tab(id).is_some_and(|t| !t.shown) {
            let index = home.map_or(usize::MAX, |h| h.1);
            return self.landing(id, |l| l.put_tab(id, Some(index)), window, cx);
        }
        if self.layout.block(id).is_none_or(|b| b.place != HIDDEN) {
            return;
        }
        let page = self.page.name();
        let standard = Layout::standard().block(id).is_some_and(|b| b.place == SIDE);
        let (place, index) = home
            .filter(|(place, _)| place == SIDE || place == page)
            .unwrap_or_else(|| (if standard { SIDE.into() } else { page.into() }, usize::MAX));
        self.landing(id, |l| l.put(id, &place, index), window, cx);
        self.follow(id);
    }

    pub fn turn(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.layout.clone();
        self.layout.turn(id);
        self.arranged(&before, window, cx);
    }

    fn follow(&mut self, id: &str) {
        self.arrange.followed = Some(id.into());
        self.arrange.follow.set(true);
    }

    /// The keys on a focused block, tab or entry of the tray.
    pub fn arrange_key(&mut self, id: &str, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let (key, plain) = (keys.key.as_str(), !keys.modifiers.modified());
        let is_tab = Page::parse(id).is_some();
        let hidden =
            self.layout.tab(id).is_some_and(|t| !t.shown) || self.layout.block(id).is_some_and(|b| b.place == HIDDEN);
        let before = self.layout.clone();
        match key {
            "enter" | "space" if plain => {
                self.click(id, window, cx);
                self.focus_on(id, window, cx);
            }
            "delete" | "backspace" if plain && !hidden => {
                let next = self.neighbour(id);
                self.hide(id, window, cx);
                match next {
                    Some(next) if !self.layout.same(&before) => self.focus_on(&next, window, cx),
                    _ => {}
                }
            }
            "left" | "up" | "right" | "down" if plain && !hidden => {
                let back = matches!(key, "left" | "up");
                let step = |at: usize| if back { at.saturating_sub(1) } else { at + 1 };
                if is_tab {
                    let at = self.layout.shown().position(|p| p.name() == id).unwrap_or(0);
                    self.layout.put_tab(id, Some(step(at)));
                } else if let Some(place) = self.layout.block(id).map(|b| b.place.clone()) {
                    self.layout.put(id, &place, step(self.layout.index(id)));
                    self.follow(id);
                }
                self.arranged(&before, window, cx);
            }
            "left" | "right" if keys.modifiers.control && !is_tab && !hidden => {
                self.carry(id, key == "right", window, cx)
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// To the next place in this direction that takes the block; the column lies before the first page.
    fn carry(&mut self, id: &str, right: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(block) = self.layout.block(id) else { return };
        let mut places = vec![SIDE];
        places.extend(self.layout.shown().map(Page::name));
        if !right {
            places.reverse();
        }
        let after = places.iter().skip_while(|p| **p != block.place).skip(1);
        let Some(to) = after.copied().find(|p| block.allows(p)) else { return };
        let before = self.layout.clone();
        self.layout.put(id, to, if to == SIDE { usize::MAX } else { 0 });
        if let Some(page) = Page::parse(to) {
            self.open(page, window, cx);
        }
        self.arranged(&before, window, cx);
        self.follow(id);
        self.focus_on(id, window, cx);
    }

    fn focus_on(&self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = self.arrange.focus.get(id) {
            focus.focus(window, cx);
        }
    }

    /// What the keyboard goes to when this one is gone.
    fn neighbour(&self, id: &str) -> Option<String> {
        let list = match self.layout.block(id) {
            Some(block) => self.layout.at(&block.place).map(|b| b.id.clone()).collect::<Vec<_>>(),
            None => self.layout.shown().map(|p| p.name().to_owned()).collect(),
        };
        let at = list.iter().position(|x| x == id)?;
        list.get(at + 1).or(at.checked_sub(1).and_then(|i| list.get(i))).cloned()
    }
}

/// Moves a scrolled part by what `time` allows; false once there is nothing left to move.
fn push(scroll: &ScrollHandle, pointer: Point<Pixels>, time: f32) -> bool {
    let (view, offset) = (scroll.bounds(), scroll.offset());
    let near = |distance: Pixels| (1. - f32::from(distance) / EDGE).clamp(0., 1.);
    let pull = near(view.bottom() - pointer.y) - near(pointer.y - view.top());
    let y = (offset.y - px(pull * SPEED * time)).clamp(-scroll.max_offset().y, px(0.));
    scroll.set_offset(point(offset.x, y));
    pull < 0. && y < px(0.) || pull > 0. && y > -scroll.max_offset().y
}
