//! The window: its two parts, state from the service, and what the pages change.
use crate::Page;
use crate::arrange::{Arrange, Phase};
use crate::draft::{Draft, clip, fits};
use crate::film::Film;
use crate::layout::SIDE;
use crate::model::{Check, Field, Layout, Panel, Stats};
use crate::motion::{self, key};
use crate::pages::daily::Chart;
use crate::replica::Tip;
use crate::screen::{Overlay, Screens};
use crate::service::{Event, Service};
use crate::states::{self, States};
use crate::{idle, pages, paths, side, ui};
use async_channel::Receiver;
use gpui::{
    Action, AnyElement, App, Bounds, ClipboardItem, Context, Div, Entity, FocusHandle, IntoElement, KeyDownEvent,
    Pixels, Render, Role, ScrollHandle, SharedString, Stateful, StyleRefinement, Subscription, Task, WeakEntity,
    Window, canvas, div, point, prelude::*, px, rgb,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::scroll::Scrollbar;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow};

/// The service writes state.json right after a command; the file is then read within `service::POLL`.
const SETTLE: Duration = Duration::from_millis(1500);
/// It can hold the file back for up to 8 s after Claude closes.
const SETTLE_LATE: Duration = Duration::from_secs(9);

#[derive(Clone, PartialEq, Action)]
#[action(namespace = busycrab, no_json)]
/// To a tab, counted from the left.
pub struct Go(pub usize);

/// One text field of the editor.
pub struct Editor {
    pub id: String,
    pub input: Entity<InputState>,
    /// Only while the page that shows it is open.
    pub film: Option<Entity<Film>>,
    draft: Draft,
    hint: String,
    _events: Subscription,
}

/// What can be taken back with a second press.
#[derive(Clone, Copy, PartialEq)]
pub enum Reset {
    Texts,
    Layout,
    State,
}

impl Reset {
    pub fn name(self) -> &'static str {
        match self {
            Self::Texts => "reset",
            Self::Layout => "restore",
            Self::State => "state-reset",
        }
    }
}

pub struct Armed {
    what: Reset,
    since: Instant,
    /// Goes up with every first press.
    pub round: usize,
    _end: Task<()>,
}

/// How long Reset waits for its second press.
pub const ARMED: Duration = Duration::from_secs(4);
/// A second press this soon is still the first one, doubled.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Checks {
    pub running: bool,
    /// The language changed on the way: the answer still comes in the old one.
    stale: bool,
    pub list: Vec<Check>,
    /// Goes up with every new list.
    pub round: usize,
}

/// The left column or the page with its tabs. Both are drawn from `Busycrab` but kept from frame to
/// frame, so a new frame of the moving picture, which lies above them, does not lay out the window.
struct Pane {
    view: WeakEntity<Busycrab>,
    side: bool,
    _changes: [Subscription; 2],
}

pub struct Busycrab {
    service: Service,
    panes: [Entity<Pane>; 2],
    /// The rooms they leave for what moves above them.
    pub screens: [Screens; 2],
    overlay: Entity<Overlay>,
    pub scroll: ScrollHandle,
    pub column_scroll: ScrollHandle,
    pub page: Page,
    /// As in state.json.
    saved: Option<Panel>,
    /// `saved` with the clicks the service has not answered yet.
    pub panel: Option<Panel>,
    held: HashMap<String, bool>,
    /// The arrangement on the screen; `held_layout` as long as the service has not taken it over.
    pub layout: Layout,
    held_layout: Option<Layout>,
    pub arrange: Arrange,
    /// No page was asked for: the first one opens once the arrangement is known.
    first: bool,
    settling: Option<Task<()>>,
    /// state.json was read again after the last command was handled.
    answered: bool,
    pub stats: Option<Rc<Stats>>,
    pub chart: Entity<Chart>,
    running: bool,
    pub editors: Vec<Editor>,
    /// Of the card on Discord.
    pub film: Entity<Film>,
    pub states: States,
    pub hovered: Option<usize>,
    focused: Option<usize>,
    /// The bar of the hour chart under the pointer.
    pub hour: Option<usize>,
    pub checks: Checks,
    clock: Option<Task<()>>,
    pub visible: bool,
    /// The window has the user's attention.
    pub active: bool,
    /// Reset was pressed once; it takes effect with a second press before the time is up.
    armed: Option<Armed>,
    resets: usize,
    /// Whose language the settings show: this window's instead of the card's.
    pub own_language: bool,
    pub focus: FocusHandle,
    _subscriptions: [Subscription; 3],
}

impl Busycrab {
    pub fn new(
        service: Service,
        inbox: Receiver<Event>,
        page: Option<Page>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        dark_frame(window);
        if let Some(hwnd) = hwnd(window) {
            idle::watch(hwnd);
        }
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let view = cx.weak_entity();
        window.on_window_should_close(cx, {
            let view = view.clone();
            move |window, cx| {
                view.update(cx, |this, cx| this.commit_all(window, cx)).ok();
                true
            }
        });
        let subscriptions = [
            window.observe_window_visibility(move |visibility, _, cx| {
                view.update(cx, |this, cx| {
                    this.visible = visibility.is_visible();
                    this.animate(cx);
                })
                .ok();
            }),
            cx.observe_window_activation(window, |this, window, cx| {
                this.active = window.is_window_active();
                // The user may have changed "Animation effects" in between.
                gpui_base::apply_system_reduce_motion(cx);
                this.animate(cx);
            }),
            // GPUI follows the system's light or dark mode here; this window is always dark.
            cx.observe_window_appearance(window, |_, window, _| dark_frame(window)),
        ];
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(event) = inbox.recv().await {
                if this.update_in(cx, |this, window, cx| this.receive(event, window, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
        let this = cx.entity();
        let chart = cx.new(|cx| Chart::new(cx));
        let pane = |side, cx: &mut Context<Self>| {
            cx.new(|cx| Pane {
                view: this.downgrade(),
                side,
                _changes: [
                    cx.observe(&this, |_, _, cx| cx.notify()),
                    // Its parts can stand in both.
                    cx.observe(&chart, |pane: &mut Pane, _, cx| {
                        if pane.view.read_with(cx, |view, _| view.shows_chart(pane.side)).unwrap_or(false) {
                            cx.notify();
                        }
                    }),
                ],
            })
        };
        let panes = [pane(true, cx), pane(false, cx)];
        crate::film::set_scale(window.scale_factor());
        let film = cx.new(Film::empty);
        let screens = <[Screens; 2]>::default();
        let mut this = Self {
            service,
            panes,
            overlay: cx.new(|_| Overlay::new(screens.clone())),
            screens,
            scroll: ScrollHandle::new(),
            column_scroll: ScrollHandle::new(),
            page: page.unwrap_or_default(),
            first: page.is_none(),
            layout: Layout::standard(),
            held_layout: None,
            arrange: Arrange::default(),
            saved: None,
            panel: None,
            held: HashMap::new(),
            settling: None,
            answered: false,
            stats: None,
            chart,
            running: false,
            editors: Vec::new(),
            states: States::new(&film, cx),
            film,
            hovered: None,
            focused: None,
            hour: None,
            checks: Checks::default(),
            clock: None,
            visible: window.is_visible(),
            active: window.is_window_active(),
            armed: None,
            resets: 0,
            own_language: false,
            focus,
            _subscriptions: subscriptions,
        };
        this.enter(cx);
        this
    }

    pub fn receive(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            Event::Panel(panel) => {
                self.answered = true;
                if self.saved.as_ref() == Some(&*panel) {
                    return;
                }
                if self.saved.as_ref().is_some_and(|old| old.lang != panel.lang) {
                    self.service.send("app"); // stats.json is worded in the panel language
                    self.checks.list.clear(); // and so are the checks
                    self.checks.stale = self.checks.running;
                    if self.page == Page::Settings {
                        self.check(cx);
                    }
                }
                gpui_component::set_locale(&panel.lang);
                self.saved = Some(*panel);
                self.refresh(window, cx);
            }
            Event::Stats(stats) => {
                let stats = Rc::new(*stats);
                self.chart.update(cx, |chart, cx| chart.show(stats.clone(), cx));
                self.stats = Some(stats);
            }
            Event::Running(running) => {
                // The rank is on every page, so its numbers are renewed on every start.
                if running && !std::mem::replace(&mut self.running, running) {
                    self.service.send("app");
                }
                self.running = running;
            }
            Event::Idle => {
                self.answered = false;
                self.settling = Some(cx.spawn_in(window, async move |this, cx| {
                    cx.background_executor().timer(SETTLE).await;
                    if !this.read_with(cx, |this, _| this.answered).unwrap_or(true) {
                        cx.background_executor().timer(SETTLE_LATE - SETTLE).await;
                    }
                    this.update_in(cx, |this, window, cx| this.settle(window, cx)).ok();
                }));
            }
            Event::Checks(list) => {
                if std::mem::take(&mut self.checks.stale) {
                    self.checks.running = false;
                    if self.page == Page::Settings {
                        self.check(cx);
                    }
                } else {
                    self.checks.running = false;
                    self.checks.list = list.unwrap_or_default();
                    self.checks.round += 1;
                }
            }
            Event::Open(page) => {
                if let Some(page) = page {
                    self.open(page, window, cx);
                }
                to_front(window);
            }
        }
        self.animate(cx);
        cx.notify();
    }

    /// Commands are answered: what state.json says now is final.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.held.clear();
        self.held_layout = None;
        self.states.settle();
        for editor in &mut self.editors {
            editor.draft.settle();
        }
        self.refresh(window, cx);
        self.states.rest();
        cx.notify();
    }

    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut panel) = self.saved.clone() else { return };
        for toggle in panel.toggles() {
            if let Some(on) = self.held.get(&toggle.id) {
                toggle.checked = *on;
            }
        }
        self.states.hold(&mut panel);
        for field in panel.fields() {
            self.edit_field(field, window, cx);
        }
        // The fields of a state are there once it was on show.
        for field in panel.preview.states.iter().flat_map(states::fields) {
            if let Some(i) = self.editors.iter().position(|e| e.id == field.id) {
                self.editors[i].refresh(field, window, cx);
            }
        }
        // Nothing changes places while the user has something in the hand.
        if self.held().is_none_or(|h| h.phase == Phase::Landing) {
            self.layout = panel.layout.clone().complete();
            if let Some(held) = &self.held_layout {
                self.layout.follow(held);
            }
        }
        let old = self.panel.replace(panel);
        self.renew_states(old, window, cx);
        if std::mem::take(&mut self.first) {
            let first = self.layout.shown().next().unwrap_or_default();
            self.open(first, window, cx);
        }
        self.stay_on_a_page(window, cx);
    }

    /// Creates the field or brings it up to date.
    pub fn edit_field(&mut self, field: &Field, window: &mut Window, cx: &mut Context<Self>) {
        match self.editors.iter().position(|e| e.id == field.id) {
            Some(i) => self.editors[i].refresh(field, window, cx),
            None => {
                let editor = self.editor(field, window, cx);
                self.editors.push(editor);
            }
        }
    }

    /// Like `press`, for the whole arrangement.
    pub fn hold_layout(&mut self, command: String, cx: &mut Context<Self>) {
        self.held_layout = Some(self.layout.clone());
        self.sent(command, cx);
    }

    /// What the window shows already waits for the answer to this.
    pub fn sent(&mut self, command: String, cx: &mut Context<Self>) {
        self.settling = None;
        self.service.send(command);
        cx.notify();
    }

    fn shows_chart(&self, side: bool) -> bool {
        self.layout
            .at(if side { SIDE } else { self.page.name() })
            .any(|b| matches!(&*b.id, "daily" | "calendar" | "models"))
    }

    fn editor(&self, field: &Field, window: &mut Window, cx: &mut Context<Self>) -> Editor {
        let index = self.editors.len();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(field.hint.clone())
                .default_value(field.value.clone())
                .validate(|text, _| fits(text))
        });
        let events = cx.subscribe_in(&input, window, move |this, _, event: &InputEvent, window, cx| {
            match event {
                InputEvent::Change => {}
                InputEvent::Focus => {
                    this.focused = Some(index);
                    let id = &this.editors[index].id;
                    if this.state().is_some_and(|s| states::fields(s).iter().any(|f| f.id == *id)) {
                        this.states.aim = id.starts_with("text:");
                        this.keep_state();
                    }
                }
                InputEvent::PressEnter { .. } => this.commit(index, window, cx),
                InputEvent::Blur => {
                    this.focused = None;
                    this.commit(index, window, cx);
                }
            }
            this.animate(cx);
            cx.notify();
        });
        let film = (self.page == Page::Animations).then(|| film(&field.art, cx)).flatten();
        Editor {
            id: field.id.clone(),
            input,
            film,
            draft: Draft::new(&field.value),
            hint: field.hint.clone(),
            _events: events,
        }
    }

    fn commit(&mut self, index: usize, window: &mut Window, cx: &mut App) {
        let Some(editor) = self.editors.get_mut(index) else { return };
        if let Some(value) = editor.draft.commit(&editor.input.read(cx).value()) {
            // The fields of a state have the start of their command in the id.
            let start = if editor.id.contains(':') { "" } else { "text:" };
            self.service.send(format!("{start}{}={value}", editor.id));
            let other = states::other(&editor.id);
            self.put(&other, &value, window, cx);
        }
    }

    pub fn commit_all(&mut self, window: &mut Window, cx: &mut App) {
        for index in 0..self.editors.len() {
            self.commit(index, window, cx);
        }
    }

    /// Puts a text that is on its way to the service into a field; `false` if it is there already.
    fn put(&mut self, id: &str, value: &str, window: &mut Window, cx: &mut App) -> bool {
        let Some(editor) = self.editors.iter_mut().find(|e| e.id == id) else { return false };
        editor.input.update(cx, |input, cx| input.set_value(value.to_owned(), window, cx));
        editor.draft.commit(value).is_some()
    }

    /// Empties a text here and wherever else it stands; `false` if it was empty.
    pub fn clear(&mut self, id: &str, window: &mut Window, cx: &mut App) -> bool {
        self.put(&states::other(id), "", window, cx);
        self.put(id, "", window, cx)
    }

    /// Does this field hold a text of the user?
    pub fn has_text(&self, field: &Field, cx: &App) -> bool {
        self.find(&field.id).is_some_and(|e| !e.input.read(cx).value().trim().is_empty())
    }

    /// The first press only shows what would go; a second one before `ARMED` is over clears it.
    pub fn press_reset(&mut self, what: Reset, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        match &self.armed {
            Some(armed) if armed.what == what && now.duration_since(armed.since) < DOUBLE_CLICK => return,
            Some(armed) if armed.what == what => {
                self.armed = None;
                match what {
                    Reset::Texts => self.reset_texts(window, cx),
                    Reset::Layout => self.restore(window, cx),
                    Reset::State => self.reset_state(window, cx),
                }
            }
            _ => {
                let end = cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(ARMED).await;
                    this.update(cx, |this, cx| this.disarm(cx)).ok();
                });
                self.resets += 1;
                self.armed = Some(Armed { what, since: now, round: self.resets, _end: end });
            }
        }
        cx.notify();
    }

    pub fn armed(&self, what: Reset) -> Option<&Armed> {
        self.armed.as_ref().filter(|a| a.what == what)
    }

    pub fn disarm(&mut self, cx: &mut Context<Self>) {
        if self.armed.take().is_some() {
            cx.notify();
        }
    }

    /// Clears the texts of the animations page. `text-reset` would take the title and the own line of
    /// the card page along, so it is only sent while those two are empty.
    fn reset_texts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = &self.panel else { return };
        let Some(group) = panel.editor.groups.get(1) else { return };
        let here: Vec<_> = group.fields.iter().map(|f| f.id.clone()).collect();
        let all = !panel.fields().any(|f| !here.contains(&f.id) && (!f.value.is_empty() || self.has_text(f, cx)));
        let mut commands = Vec::new();
        for id in here {
            if self.clear(&id, window, cx) {
                commands.push(format!("text:{id}="));
            }
        }
        if all && commands.len() > 1 {
            commands = vec!["text-reset".into()];
        }
        for command in commands {
            self.service.send(command);
        }
    }

    /// Shows a click at once; the service's answer follows.
    pub fn press(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(panel) = &mut self.panel else { return };
        let before = panel.clone();
        panel.press(id);
        let old = before.clone().toggles().map(|t| (t.id.clone(), t.checked)).collect::<HashMap<_, _>>();
        for toggle in panel.toggles() {
            if old.get(&toggle.id) != Some(&toggle.checked) {
                self.held.insert(toggle.id.clone(), toggle.checked);
            }
        }
        if *panel != before {
            if self.state().is_some_and(|s| s.shown.id == id || s.parts.iter().any(|t| t.id == id)) {
                self.keep_state();
            }
            self.sent(id.to_owned(), cx);
        }
    }

    /// Pages that are hidden have no tab to leave them by, so they do not open.
    pub fn open(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.first = false;
        if self.page == page || !self.layout.shown().any(|p| p == page) {
            return;
        }
        self.commit_all(window, cx);
        self.focus.focus(window, cx);
        self.page = page;
        self.armed = None;
        self.scroll.set_offset(Default::default());
        // The places on the new page are not known yet.
        let mut places = self.arrange.places.borrow_mut();
        for block in self.layout.at(page.name()) {
            places.remove(&*block.id);
        }
        drop(places);
        self.enter(cx);
        cx.notify();
    }

    /// Nothing is under the pointer any more.
    pub fn rest(&mut self, cx: &mut Context<Self>) {
        self.hovered = None;
        self.hour = None;
        // A day chosen in the column stays chosen on every page.
        if self.arrange.on || !self.shows_chart(true) {
            self.chart.update(cx, |chart, cx| chart.release(cx));
        }
        self.animate(cx);
    }

    fn enter(&mut self, cx: &mut Context<Self>) {
        self.rest(cx);
        let arts: HashMap<_, _> = match &self.panel {
            Some(panel) if self.page == Page::Animations => {
                panel.fields().map(|f| (f.id.clone(), f.art.clone())).collect()
            }
            _ => HashMap::new(),
        };
        for editor in &mut self.editors {
            editor.draft.saves = 0; // a confirmation is not repeated on the next visit
            editor.film = arts.get(&editor.id).and_then(|art| film(art, cx));
        }
        if self.layout.at(self.page.name()).any(|b| crate::blocks::counts(&b.id)) {
            self.service.send("app");
        }
        if self.page == Page::Settings && self.checks.list.is_empty() {
            self.check(cx);
        }
        self.animate(cx);
    }

    pub fn check(&mut self, cx: &mut Context<Self>) {
        if !std::mem::replace(&mut self.checks.running, true) {
            self.service.doctor();
            cx.notify();
        }
    }

    /// Is the card on Discord right now? A state file left over from an earlier run does not count.
    pub fn live(&self) -> bool {
        self.running && self.panel.as_ref().is_some_and(|p| p.state == "live")
    }

    /// False while state.json is from a service that has stopped and is about to be rewritten.
    pub fn current(&self) -> bool {
        self.running || self.panel.as_ref().is_some_and(|p| p.state != "live")
    }

    /// Runs exactly the pictures and the timer that can be seen.
    pub fn animate(&mut self, cx: &mut Context<Self>) {
        // A picture behind other windows rests on the frame it shows; the timer goes on.
        let seen = self.visible && self.active;
        let card = self.visible && self.live();
        let art = self.panel.as_ref().map(|p| {
            if p.art.is_empty() {
                p.fields().find(|f| f.id == "idle").map(|f| f.art.as_str()).unwrap_or_default()
            } else {
                &p.art
            }
        });
        if let Some(path) = art.and_then(art_path) {
            if !self.film.read(cx).shows(&path) {
                // The preview may go on with the picture that leaves here.
                self.states.film.update(cx, |film, cx| film.pair(false, cx));
            }
            self.film.update(cx, |film, cx| {
                film.show(path, cx);
                film.play(card && seen, cx);
            });
        }
        self.animate_states(cx);
        for (i, editor) in self.editors.iter().enumerate() {
            if let Some(film) = &editor.film {
                let on = seen && (self.hovered == Some(i) || self.focused == Some(i));
                film.update(cx, |film, cx| film.play(on, cx));
            }
        }
        let start = self.since();
        if !card && !(self.visible && self.previews()) {
            self.clock = None;
        } else if self.clock.is_none() {
            self.clock = Some(cx.spawn(async move |this, cx| {
                loop {
                    let rest = 1000 - (now() - start).rem_euclid(1000);
                    cx.background_executor().timer(Duration::from_millis(rest as u64 + 5)).await;
                    // The timers lie above the panes, beside this picture.
                    if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                        return;
                    }
                }
            }));
        }
    }

    /// Draws the timers anew; a picture that plays does it anyway.
    fn tick(&mut self, cx: &mut Context<Self>) {
        if !self.film.read(cx).is_playing() {
            self.overlay.update(cx, |_, cx| cx.notify());
        }
    }

    pub fn hover(&mut self, index: usize, on: bool, cx: &mut Context<Self>) {
        if on {
            self.hovered = Some(index);
        } else if self.hovered == Some(index) {
            self.hovered = None;
        }
        self.animate(cx);
    }

    pub fn find(&self, id: &str) -> Option<&Editor> {
        self.editors.iter().find(|e| e.id == id)
    }

    /// Follows the title field while the user types.
    pub fn card_title(&self, panel: &Panel, cx: &App) -> String {
        let Some(field) = panel.fields().find(|f| f.id == "appName") else { return panel.title.clone() };
        let typed = self.find("appName").map(|e| e.input.read(cx).value()).unwrap_or_default();
        if typed.trim().is_empty() { field.hint.clone() } else { typed.trim().to_owned() }
    }

    /// The pages as words on top, with a line that glides to the open one, and the way to arrange them.
    fn tabs(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let shown = self.panel.is_some().then(|| self.layout.pages.iter().filter(|t| t.shown)).into_iter().flatten();
        let shown = shown.filter_map(|t| Some((Page::parse(&t.id)?, self.label(&t.id, &t.label)))).collect::<Vec<_>>();
        let (count, chosen) = (shown.len(), shown.iter().position(|(page, _)| *page == self.page));
        let on = self.arrange.on;
        let arranging = self.arranging(window, cx);
        let choice = ui::Choice::new("tabs", count, chosen, window, cx);
        let places = &self.arrange.places;
        let items = shown.iter().enumerate().map(|(i, (page, label))| {
            let page = *page;
            let held = self.held().is_some_and(|h| h.id == page.name());
            let (item, t, hover) = motion::still(on, || choice.item(i, page.name(), label, Role::Tab, window, cx));
            let item = item
                .min_w_0()
                .h(px(30.))
                .px(ui::TAB_PADDING - px(1.))
                .pb(px(5.))
                .rounded(px(7.))
                .flex()
                .items_center()
                .text_size(px(14.))
                .text_color(motion::mix(ui::MUTED, ui::TEXT, t.max(hover)))
                .when(held, |s| s.invisible())
                .on_click(cx.listener(move |this, _, window, cx| this.open(page, window, cx)))
                .child(div().min_w_0().truncate().child(label.clone()));
            let tools = if on && !held { self.tab_tools(page, label, arranging, window, cx) } else { Vec::new() };
            motion::Settle::new(
                crate::arrange::tab(page.name()),
                "tabs",
                places,
                div().relative().flex().min_w_0().child(item).children(tools),
            )
        });
        let items = items.collect::<Vec<_>>();
        // The words come once, with the first state.json.
        let t = motion::enter(key("tabs", "words"), motion::CALM, window, cx) * if count > 0 { 1. } else { 0. };
        // What has scrolled up ends at a hairline.
        let edge = (-f32::from(self.scroll.offset().y) / 16.).clamp(0., 1.);
        // The line of the open tab is not there while that tab is in the hand.
        let lifted = self.held().is_some_and(|h| h.id == self.page.name());
        let line = motion::ease(key("tabs", "line"), if lifted { 0. } else { 1. }, motion::QUICK, window, cx);
        let width = ui::content_width(window);
        let words = shown.iter().map(|(_, label)| ui::length(label) * 1.08 + 22.).sum::<f32>();
        let edit = (count > 0).then(|| self.edit(f32::from(width) - words, arranging, window, cx));
        div()
            .flex_none()
            .relative()
            .pt(px(16.))
            .flex()
            .justify_center()
            .child(motion::place(places, "tabs"))
            .child(div().absolute().bottom_0().w_full().h(px(1.)).bg(rgb(0x363530)).opacity(edge))
            .child(
                div()
                    .w(width)
                    .flex()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        choice
                            .tabs(div().id("tabs").role(Role::TabList), line)
                            .min_w_0()
                            .mx(-ui::TAB_PADDING)
                            .flex()
                            .opacity(t)
                            .children(items),
                    )
                    .children(edit),
            )
            .child(ui::unmoved())
    }

    /// An older service has the words of the pages elsewhere.
    fn label(&self, id: &str, label: &str) -> String {
        let Some(text) = self.panel.as_ref().map(|p| &p.text).filter(|_| label.is_empty()) else {
            return label.to_owned();
        };
        match id {
            "card" => &text.card,
            "animations" => &text.animations,
            "stats" => &text.stats,
            _ => &text.settings,
        }
        .clone()
    }

    /// The button to arrange the window, on the page with the settings, and to be done with it, on every
    /// page. Its place stays free everywhere, so the tabs never move. `room`: beside the tabs; without
    /// enough of it a sign stands for the word.
    fn edit(&self, room: f32, t: f32, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let there = self.arrange.on || self.page == Page::Settings;
        let shown = motion::ease(key("arrange", "there"), if there { 1. } else { 0. }, motion::CALM, window, cx);
        // On its way out it says what it said before.
        let on = self.arrange.on || !there && t > 0.;
        let text = self.panel.as_ref().map(|p| p.layout.text.clone()).unwrap_or_default();
        let label = if on { &text.done } else { &text.edit };
        let long = ui::length(&text.done).max(ui::length(&text.edit)) + 40.;
        let part = |on: bool| {
            div().size(px(5.)).rounded(px(1.5)).bg(motion::mix(
                if on { ui::ACCENT } else { ui::MUTED },
                ui::ON_CHOSEN,
                t,
            ))
        };
        let sign = || {
            if on {
                return ui::strong("✓").font_family(ui::SYMBOLS);
            }
            let row = |a, b| div().flex().gap(px(2.)).child(part(a)).child(part(b));
            div().flex().flex_col().gap(px(2.)).child(row(false, false)).child(row(false, true))
        };
        let wide = room >= long;
        let tip = SharedString::from(label.clone());
        let look = |button: Stateful<Div>, hover: f32| {
            button
                .flex_none()
                .h(px(26.))
                .px(px(10.))
                // The word ends with the page below it; its frame needs room.
                .mr(px(-10. * (1. - t)))
                .rounded(px(8.))
                .flex()
                .items_center()
                .text_size(px(12.5))
                .bg(motion::blend(ui::veil(ui::CLEAR, ui::FILL_HOVER, hover), ui::CHOSEN, t))
                .text_color(motion::mix(ui::MUTED, ui::ON_CHOSEN, t))
                .map(|s| if wide { s.child(label.clone()) } else { s.child(sign()) })
                .opacity(shown)
        };
        if !there {
            let gone = div().id("arrange-gone").border_1().border_color(gpui::transparent_black());
            return look(gone, 0.).when(shown == 0., |s| s.invisible());
        }
        let (button, hover) = ui::press("arrange", Role::Button, window, cx);
        look(button, hover)
            .aria_label(label.clone())
            .debug_selector(|| "arrange".into())
            .when(!wide, |s| s.tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into()))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.arrange(!on, window, cx);
                if !this.arrange.on && this.page != Page::Settings {
                    // The button is gone, and the keyboard with it.
                    this.focus.focus(window, cx);
                }
            }))
    }

    fn content(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let page = self.page.name();
        // Nothing of what stands here can be drawn yet.
        let empty = self.stats.is_none() && self.layout.at(page).next().is_some();
        let waits = self.panel.is_none() || empty && self.layout.at(page).all(|b| crate::blocks::counts(&b.id));
        let content = if waits && !self.arrange.on {
            vec![pages::waiting(window, cx).into_any_element()]
        } else {
            self.stand(page, window, cx)
        };
        let (rise, opacity) = self.entrance(window, cx);
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                div().id(page).size_full().track_scroll(&self.scroll).overflow_y_scroll().child(
                    div()
                        .relative()
                        .top(px(rise))
                        .opacity(opacity)
                        .w_full()
                        .px(ui::PADDING)
                        .pt(px(20.))
                        .pb(px(26.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(motion::place(&self.arrange.places, "page"))
                        .child(div().w(ui::content_width(window)).flex().flex_col().children(content)),
                ),
            )
            .child(self.follow_keys(&self.scroll))
            .child(div().absolute().inset_0().child(Scrollbar::vertical(&self.scroll)))
            .into_any_element()
    }

    /// Comes after everything that scrolls, so every control has its place: brings the one the keyboard
    /// reached or moved into view.
    pub fn follow_keys(&self, scroll: &ScrollHandle) -> impl IntoElement + use<> {
        let scroll = scroll.clone();
        let moved = self.arrange.followed.clone().filter(|_| self.arrange.follow.get());
        let place = moved.as_deref().and_then(|id| Some(self.layout.block(id)?.place == SIDE));
        let here = place == Some(self.column_scroll.bounds() == scroll.bounds());
        let moved = moved.filter(|_| here);
        let places = self.arrange.places.clone();
        if here {
            self.arrange.follow.set(false);
        }
        canvas(
            move |_, window, _| {
                let moved = moved.and_then(|id| places.borrow().get(&*id).copied());
                let Some(way) = moved.or(ui::reached()).map(|b| way_into_view(b, scroll.bounds())) else { return };
                let offset = scroll.offset();
                let y = (offset.y + way).clamp(-scroll.max_offset().y, px(0.));
                if y != offset.y {
                    scroll.set_offset(point(offset.x, y));
                    window.request_animation_frame();
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_0()
    }

    /// A page rises into place, the first one together with the window. It is legible from its first
    /// frames, so a change of page never shows an empty window.
    pub fn entrance(&self, window: &mut Window, cx: &mut Context<Self>) -> (f32, f32) {
        let t = motion::enter(key(self.page.name(), "page"), motion::CALM, window, cx);
        (10. * (1. - t), 0.25 + 0.75 * t)
    }
}

/// How far the page has to move for `target` to be inside `view` with some room around it.
fn way_into_view(target: Bounds<Pixels>, view: Bounds<Pixels>) -> Pixels {
    let (top, bottom) = (view.top() + px(20.) - target.top(), view.bottom() - px(20.) - target.bottom());
    // Something higher than the window shows its start.
    if top > px(0.) || bottom < top { top } else { bottom.min(px(0.)) }
}

impl Editor {
    fn refresh(&mut self, field: &Field, window: &mut Window, cx: &mut Context<Busycrab>) {
        let input = self.input.read(cx);
        let editing = gpui::Focusable::focus_handle(input, cx).is_focused(window);
        let text = self.draft.refresh(&field.value, &input.value(), editing);
        let hint = (self.hint != field.hint).then(|| field.hint.clone());
        if text.is_some() || hint.is_some() {
            self.input.update(cx, |input, cx| {
                if let Some(text) = text {
                    input.set_value(text, window, cx);
                }
                if let Some(hint) = &hint {
                    input.set_placeholder(hint.clone(), window, cx);
                }
            });
        }
        if let Some(hint) = hint {
            self.hint = hint;
        }
        if let (Some(film), Some(path)) = (&self.film, art_path(&field.art)) {
            film.update(cx, |film, cx| film.show(path, cx));
        }
    }

    /// How many texts were saved since the page was opened.
    pub fn saves(&self) -> usize {
        self.draft.saves
    }

    /// Types `text` at the caret and leaves the caret behind it.
    pub fn insert(&self, text: &'static str, window: &mut Window, cx: &mut App) {
        self.input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.replace(text, window, cx);
        });
    }

    /// The limit refuses a paste that is too long; this pastes the part that fits.
    pub fn paste(input: &Entity<InputState>, item: &ClipboardItem, window: &mut Window, cx: &mut App) -> bool {
        let Some(text) = item.text() else { return false };
        input.update(cx, |input, cx| {
            let units = |s: &str| s.encode_utf16().count();
            let line = text.split(['\r', '\n', '\t']).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
            let kept = units(&input.value()) - units(&input.selected_value());
            let room = crate::draft::MAX_TEXT.saturating_sub(kept);
            if units(&line) <= room {
                return false;
            }
            input.replace(SharedString::from(clip(&line, room).to_owned()), window, cx);
            true
        })
    }
}

impl Render for Pane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let draw = |view: &mut Busycrab, cx: &mut Context<Busycrab>| {
            view.screens[usize::from(!self.side)].borrow_mut().clear();
            if self.side {
                side::render(view, window, cx)
            } else {
                let page = view.content(window, cx);
                let (tabs, tray) = (view.tabs(window, cx), view.tray(window, cx));
                div().size_full().flex().flex_col().child(tabs).child(page).children(tray).into_any_element()
            }
        };
        self.view.update(cx, draw).unwrap_or_else(|_| div().into_any_element())
    }
}

impl Render for Busycrab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let [side, page] = self.panes.clone().map(|pane| pane.cached(StyleRefinement::default().size_full()));
        div()
            .id("window")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, go: &Go, window, cx| {
                let page = this.layout.shown().nth(go.0);
                if let Some(page) = page {
                    this.open(page, window, cx);
                }
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key != "escape" {
                } else if this.arrange.hand.as_ref().is_some_and(|h| h.phase != Phase::Landing) {
                    this.let_go(false, window, cx);
                } else if this.armed.is_some() {
                    this.disarm(cx);
                } else {
                    this.arrange(false, window, cx);
                }
            }))
            .size_full()
            // The Tab key goes from the tabs to the page and then to the column.
            .flex()
            .flex_row_reverse()
            .bg(rgb(ui::BACK))
            .font(ui::font(self.panel.as_ref().map_or("", |p| &p.lang)))
            .text_size(px(13.))
            .line_height(gpui::relative(1.4))
            .text_color(rgb(ui::TEXT))
            .child(div().flex_1().min_w_0().h_full().overflow_hidden().relative().child(page))
            .child(div().relative().flex_none().w(ui::side_width(window)).h_full().overflow_hidden().child(side))
            .child(div().absolute().inset_0().child(self.overlay.clone()))
            .children(self.hand(window, cx))
    }
}

fn film(art: &str, cx: &mut App) -> Option<Entity<Film>> {
    let path = art_path(art)?;
    Some(cx.new(|cx| Film::new(path, cx)))
}

pub fn art_path(art: &str) -> Option<std::path::PathBuf> {
    (!art.is_empty()).then(|| paths::root().join("art").join(art))
}

/// Epoch milliseconds.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn hwnd(window: &Window) -> Option<HWND> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(HWND(handle.hwnd.get() as _)),
        _ => None,
    }
}

/// A dark title bar in the colour of the left column.
fn dark_frame(window: &Window) {
    let Some(hwnd) = hwnd(window) else { return };
    let [_, r, g, b] = ui::SIDE.to_be_bytes();
    let values = [(DWMWA_USE_IMMERSIVE_DARK_MODE, 1), (DWMWA_CAPTION_COLOR, u32::from_le_bytes([r, g, b, 0]))];
    for (attribute, value) in values {
        // SAFETY: both attributes are four bytes long. Windows 10 refuses the second one, which is fine.
        unsafe { DwmSetWindowAttribute(hwnd, attribute, (&raw const value).cast(), 4).ok() };
    }
}

fn to_front(window: &Window) {
    let Some(hwnd) = hwnd(window) else { return };
    // SAFETY: plain calls with the handle of the open window.
    unsafe {
        if IsIconic(hwnd).as_bool() {
            ShowWindow(hwnd, SW_RESTORE).ok().ok();
        }
        SetForegroundWindow(hwnd).ok().ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::App as Test;
    use gpui::{TestAppContext, size};

    #[gpui::test]
    fn the_page_follows_the_keyboard(cx: &mut TestAppContext) {
        let mut app = Test::open(Page::Card, cx);
        app.cx.simulate_resize(size(px(720.), px(300.)));
        app.rest();
        let scrolled = |app: &mut Test| app.view.read_with(app.cx, |v, _| v.scroll.offset().y);
        app.cx.simulate_keystrokes("tab");
        app.rest();
        assert_eq!(scrolled(&mut app), px(0.), "the tabs are not on the page");
        app.cx.simulate_keystrokes("shift-tab shift-tab");
        app.rest();
        assert_eq!(scrolled(&mut app), px(0.), "nor is the column");
        app.cx.simulate_keystrokes("shift-tab");
        app.rest();
        assert!(scrolled(&mut app) < px(0.), "the last control is far down");
        app.view.clone().update_in(app.cx, |v, window, cx| v.open(Page::Settings, window, cx));
        app.rest();
        assert_eq!(scrolled(&mut app), px(0.), "a page starts at its top");
    }

    #[test]
    fn the_page_moves_only_as_far_as_the_control_needs() {
        let view = Bounds::new(point(px(0.), px(0.)), size(px(700.), px(480.)));
        let way = |y: f32, height: f32| {
            f32::from(way_into_view(Bounds::new(point(px(0.), px(y)), size(px(90.), px(height))), view))
        };
        assert_eq!(way(200., 30.), 0.);
        assert_eq!(way(470., 30.), -40.);
        assert_eq!(way(-50., 30.), 70.);
        assert_eq!(way(300., 600.), -280., "the start of something higher than the window");
    }
}
