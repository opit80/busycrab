//! The window without a screen, a service or files.
use crate::Page;
use crate::model::{Layout, Panel, Stats, parse_panel, parse_stats};
use crate::service::{Event, Service};
use crate::view::{Busycrab, Reset};
use async_channel::Sender;
use gpui::{AppContext, Entity, EntityInputHandler, TestAppContext, VisualTestContext, px, size};
use serde_json::json;
use std::time::Duration;

const FRAME: Duration = Duration::from_millis(16);

pub struct App<'a> {
    pub view: Entity<Busycrab>,
    pub cx: &'a mut VisualTestContext,
    events: Sender<Event>,
    sent: Box<dyn Fn() -> Vec<String>>,
}

pub fn panel(name: &str, line: &str, plain: bool) -> Panel {
    let toggle = |id: &str, checked: bool| json!({ "id": id, "label": id, "checked": checked });
    let field = |id: &str, value: &str| json!({ "id": id, "label": id, "value": value, "hint": "hint" });
    let state = json!({ "panel": {
        "visible": true, "lang": "tr", "state": "waiting", "title": name, "details": "scene", "line": "model",
        "discord": { "heading": "Playing", "name": name, "details": "scene", "state": line, "hover": "hover", "badge": "rank-1.png", "badgeHover": "rank" },
        "stats": [{ "label": "24", "value": "536 M" }, { "label": "time", "value": "8:59" }, { "label": "streak", "value": "53" }],
        "show": toggle("show", true), "snooze": toggle("snooze", false),
        "chips": { "title": "chips", "items": [toggle("showModel", true), toggle("showTokens", false)] },
        "tone": { "title": "tone", "items": [toggle("tone:plain", plain), toggle("tone:playful", !plain)] },
        "switches": [toggle("friends", false)],
        "languages": { "card": [toggle("card:auto", true)], "panel": [toggle("panel:auto", true)] },
        "editor": { "reset": "reset", "groups": [
            { "title": "card", "fields": [field("appName", name), field("ownLine", line)] },
            { "title": "texts", "fields": [field("coding", ""), field("idle", "")] },
        ] },
        "text": { "card": "card", "animations": "animations", "stats": "stats", "settings": "settings" },
    } });
    Panel { layout: layout(), ..parse_panel(&state.to_string()).unwrap() }
}

/// The default one with the words of the service.
pub fn layout() -> Layout {
    let mut layout = Layout::standard();
    layout.blocks.iter_mut().for_each(|b| b.label = b.id.clone());
    layout
}

/// The same with a preview of four states and the general one; `change` the states.
pub fn preview(current: Option<&str>, change: impl FnOnce(&mut serde_json::Value)) -> Panel {
    let field = |id: String, hint: &str| json!({ "id": id, "label": "field", "value": "", "hint": hint });
    let states = ["thinking", "coding", "team", "idle"].map(|id| {
        let part = |part: &str| json!({ "id": format!("state:{id}:{part}"), "label": part, "checked": true });
        json!({
            "id": id, "label": id, "custom": false, "shown": part("shown"), "art": format!("snow/{id}.gif"),
            "details": id, "lines": ["one", "two", "three"], "hover": "hover", "badge": "rank-1.png", "badgeHover": "rank",
            "text": field(format!("text:{id}"), if id == "team" { "{n} agents" } else { id }),
            "ownLine": field(format!("state:{id}:ownLine"), ""), "parts": [part("showModel"), part("showTokens")],
            "picture": id, "costume": "general", "background": "general", "dressed": id == "coding",
        })
    });
    let mut general = states[1].clone();
    general["id"] = json!("general");
    general["text"]["id"] = json!("");
    general["ownLine"] = field("ownLine".into(), "");
    general["parts"] = json!([
        { "id": "showModel", "label": "model", "note": "one", "checked": true, "at": 0 },
        { "id": "showTokens", "label": "tokens", "note": "new", "checked": false, "at": -1 },
    ]);
    let named = |id: &str| json!({ "id": id, "label": id, "art": format!("snow/{id}.gif") });
    let pictures = ["thinking", "coding", "team", "idle"].map(named);
    let mut json = json!({
        "current": current, "rotateSec": 20, "states": states, "general": general, "pictures": pictures,
        "costumes": [named("general"), named("opus")], "backgrounds": [named("general"), named("night")],
        "text": { "preview": "preview", "now": "now", "text": "text", "parts": "parts", "picture": "pictures", "reset": "reset", "all": "all", "one": "one", "turns": "turns", "back": "back", "next": "next" },
    });
    change(&mut json["states"]);
    Panel { preview: serde_json::from_value(json).unwrap(), ..panel("", "", true) }
}

/// 200 days, the last cell of the 26 weeks being today.
fn stats() -> Stats {
    let days = (0..200).map(|i| json!({ "date": format!("day {i}"), "short": "d", "tokens": i % 5 * 10, "text": "x", "split": [{ "tokens": i % 5 * 10 }] }));
    let ranges = [("7", 7), ("30", 30), ("90", 90), ("all", 200)]
        .map(|(id, count)| json!({ "id": id, "label": id, "count": count, "total": "3,1", "averageTokens": 20, "ticks": [{ "tokens": 0 }, { "tokens": 50, "text": "50" }] }));
    let stats = json!({
        "rank": { "level": 1, "name": "rank", "progress": 0.5 },
        "tiles": [{ "label": "best", "value": "12" }],
        "daily": { "title": "daily", "models": ["a"], "days": days.collect::<Vec<_>>(), "ranges": ranges },
        "days": { "cells": (0..182).map(|i| json!({ "shade": i % 5 })).collect::<Vec<_>>() },
        "hours": { "busiest": 3, "bars": (0..24).map(|i| json!({ "label": "h", "text": "1", "height": i as f32 / 24. })).collect::<Vec<_>>() },
        "models": { "rows": [{ "name": "a", "share": 1 }] },
    });
    parse_stats(&stats.to_string()).unwrap()
}

impl<'a> App<'a> {
    pub fn open(page: Page, cx: &'a mut TestAppContext) -> Self {
        Self::start(Some(page), panel("", "", true), cx)
    }

    pub fn start(page: Option<Page>, panel: Panel, cx: &'a mut TestAppContext) -> Self {
        cx.update(crate::start);
        let (service, sent) = Service::fake();
        let (events, inbox) = async_channel::unbounded();
        let mut view = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let busycrab = cx.new(|cx| Busycrab::new(service, inbox, page, window, cx));
            view = Some(busycrab.clone());
            gpui_component::Root::new(busycrab, window, cx)
        });
        let mut app = Self { view: view.unwrap(), cx, events, sent: Box::new(sent) };
        app.cx.update(|window, _| window.activate_window());
        app.answer(Event::Panel(panel.into()));
        app.answer(Event::Stats(stats().into()));
        app.sent();
        app
    }

    pub fn answer(&mut self, event: Event) {
        self.events.send_blocking(event).unwrap();
        self.cx.run_until_parked();
    }

    pub fn sent(&self) -> Vec<String> {
        (self.sent)()
    }

    pub fn page(&self) -> Page {
        self.view.read_with(self.cx, |v, _| v.page)
    }

    pub fn focus(&mut self, id: &str) {
        let input = self.view.read_with(self.cx, |v, _| v.find(id).unwrap().input.clone());
        self.cx.update(|window, cx| input.update(cx, |input, cx| input.focus(window, cx)));
        self.cx.run_until_parked();
    }

    pub fn text(&self, id: &str) -> String {
        self.view.read_with(self.cx, |v, cx| v.find(id).unwrap().input.read(cx).value().to_string())
    }

    /// Lets time pass until the window stops asking for frames; returns how many it drew.
    pub fn rest(&mut self) -> usize {
        for frames in 0..250 {
            self.cx.executor().advance_clock(FRAME);
            self.cx.run_until_parked();
            if self.cx.update(|window, cx| window.simulate_next_frame(cx)) == 0 {
                return frames;
            }
            self.cx.run_until_parked();
        }
        panic!("the window keeps drawing");
    }
}

#[gpui::test]
fn ctrl_and_a_number_open_the_pages(cx: &mut TestAppContext) {
    let app = App::open(Page::Card, cx);
    for (key, page) in
        [("ctrl-2", Page::Animations), ("ctrl-3", Page::Stats), ("ctrl-4", Page::Settings), ("ctrl-1", Page::Card)]
    {
        app.cx.simulate_keystrokes(key);
        assert!(app.page() == page, "{key}");
    }
    assert_eq!(app.sent(), ["app", "doctor"], "the numbers and the checks are fetched on the first visit");
}

#[gpui::test]
fn enter_blur_and_a_page_change_send_a_text_once(cx: &mut TestAppContext) {
    let mut app = App::open(Page::Card, cx);
    app.focus("appName");
    app.cx.simulate_input("Yengeç 🦀");
    let title = app.view.read_with(app.cx, |v, cx| v.card_title(v.panel.as_ref().unwrap(), cx));
    assert_eq!(title, "Yengeç 🦀", "the card shows it at once");
    assert!(app.sent().is_empty(), "nothing is sent while typing");
    app.cx.simulate_keystrokes("enter");
    assert_eq!(app.sent(), ["text:appName=Yengeç 🦀"]);
    app.cx.simulate_keystrokes("tab");
    assert!(app.sent().is_empty(), "already sent");

    app.focus("ownLine");
    app.cx.simulate_input("ığüşöç");
    app.focus("appName");
    assert_eq!(app.sent(), ["text:ownLine=ığüşöç"]);

    app.cx.simulate_input("!");
    app.cx.simulate_keystrokes("ctrl-2");
    assert_eq!(app.sent(), ["text:appName=Yengeç 🦀!"]);
}

#[gpui::test]
fn escape_keeps_the_text_and_closing_sends_it(cx: &mut TestAppContext) {
    let mut app = App::open(Page::Card, cx);
    app.focus("ownLine");
    app.cx.simulate_input("yarım");
    app.cx.simulate_keystrokes("escape");
    assert_eq!(app.text("ownLine"), "yarım");
    app.sent();
    app.cx.simulate_input(" kalan");
    assert!(app.cx.simulate_close());
    assert!(app.sent().last().is_some_and(|c| c.starts_with("text:ownLine=") && c.contains("kalan")));
}

#[gpui::test]
fn news_from_the_service_never_replaces_a_text_being_edited(cx: &mut TestAppContext) {
    let mut app = App::open(Page::Card, cx);
    app.focus("ownLine");
    app.cx.simulate_input("benim");
    app.answer(Event::Panel(panel("Yeni", "eski", true).into()));
    assert_eq!((app.text("ownLine").as_str(), app.text("appName").as_str()), ("benim", "Yeni"));
}

#[gpui::test]
fn a_saved_text_is_confirmed(cx: &mut TestAppContext) {
    let mut app = App::open(Page::Card, cx);
    app.focus("appName");
    app.cx.simulate_input("Ad");
    app.cx.simulate_keystrokes("enter");
    let saves = |app: &App| app.view.read_with(app.cx, |v, _| v.find("appName").unwrap().saves());
    assert_eq!(saves(&app), 0);
    app.answer(Event::Panel(panel("Ad", "", true).into()));
    assert_eq!(saves(&app), 1);
}

/// Time for the double click guard, or for half of the wait.
const MOMENT: Duration = Duration::from_millis(700);

#[gpui::test]
fn reset_waits_for_a_second_press(cx: &mut TestAppContext) {
    let mut app = App::open(Page::Animations, cx);
    let press =
        |app: &mut App| app.view.clone().update_in(app.cx, |v, window, cx| v.press_reset(Reset::Texts, window, cx));
    for id in ["coding", "idle"] {
        app.focus(id);
        app.cx.simulate_input("benim");
        app.cx.simulate_keystrokes("enter");
    }
    app.sent();

    press(&mut app);
    press(&mut app);
    assert_eq!(app.text("coding"), "benim", "a double click is one press");
    app.cx.executor().advance_clock(crate::view::ARMED);
    app.cx.run_until_parked();
    press(&mut app);
    assert_eq!(app.text("coding"), "benim", "the first press was forgotten");
    app.cx.simulate_keystrokes("escape");
    app.cx.executor().advance_clock(MOMENT);
    press(&mut app);
    assert!(app.sent().is_empty(), "escape takes the first press back");

    app.cx.executor().advance_clock(MOMENT);
    press(&mut app);
    assert_eq!((app.text("coding"), app.text("idle")), Default::default());
    assert_eq!(app.sent(), ["text-reset"]);
}

#[gpui::test]
fn reset_leaves_the_texts_of_the_card_page(cx: &mut TestAppContext) {
    let mut app = App::open(Page::Card, cx);
    for (page, id) in [(Page::Card, "ownLine"), (Page::Animations, "coding")] {
        app.view.clone().update_in(app.cx, |v, window, cx| v.open(page, window, cx));
        app.focus(id);
        app.cx.simulate_input("benim");
        app.cx.simulate_keystrokes("enter");
    }
    app.sent();
    for _ in 0..2 {
        app.view.clone().update_in(app.cx, |v, window, cx| v.press_reset(Reset::Texts, window, cx));
        app.cx.executor().advance_clock(MOMENT);
    }
    assert_eq!((app.text("ownLine").as_str(), app.text("coding").as_str()), ("benim", ""));
    assert_eq!(app.sent(), ["text:coding="]);
}

#[gpui::test]
fn a_click_shows_at_once_and_settles_to_the_file(cx: &mut TestAppContext) {
    let mut app = App::open(Page::Card, cx);
    let playful = |app: &App| app.view.read_with(app.cx, |v, _| v.panel.as_ref().unwrap().tone.items[1].checked);
    app.view.clone().update(app.cx, |v, cx| v.press("tone:playful", cx));
    assert!(playful(&app));
    assert_eq!(app.sent(), ["tone:playful"]);
    app.answer(Event::Panel(panel("other", "", true).into()));
    assert!(playful(&app), "older news does not undo the click");
    app.answer(Event::Idle);
    app.answer(Event::Panel(panel("later", "", true).into()));
    app.cx.executor().advance_clock(Duration::from_secs(2));
    app.cx.run_until_parked();
    assert!(!playful(&app), "the service has the last word");
}

#[gpui::test]
fn nothing_is_drawn_once_every_motion_has_ended(cx: &mut TestAppContext) {
    let mut app = App::open(Page::Card, cx);
    app.rest();
    for page in [Page::Animations, Page::Stats, Page::Settings, Page::Card] {
        app.view.clone().update_in(app.cx, |v, window, cx| v.open(page, window, cx));
        let frames = app.rest();
        assert!((5..80).contains(&frames), "{}: {frames} frames", page.name());
    }
}

#[gpui::test]
fn without_animation_effects_everything_is_in_place_at_once(cx: &mut TestAppContext) {
    let mut app = App::open(Page::Card, cx);
    app.cx.update(|_, cx| cx.set_reduce_motion(true));
    app.rest();
    for page in [Page::Animations, Page::Stats, Page::Settings, Page::Card] {
        app.view.clone().update_in(app.cx, |v, window, cx| v.open(page, window, cx));
        // One more frame at most, to place the marks behind the chosen items.
        let frames = app.rest();
        assert!(frames <= 2, "{}: {frames} frames", page.name());
    }
}

#[gpui::test]
fn a_composed_word_is_sent_only_when_it_is_finished(cx: &mut TestAppContext) {
    let mut app = App::open(Page::Card, cx);
    app.focus("ownLine");
    let input = app.view.read_with(app.cx, |v, _| v.find("ownLine").unwrap().input.clone());
    input.update_in(app.cx, |input, window, cx| {
        input.replace_and_mark_text_in_range(None, "にほん", None, window, cx);
    });
    app.answer(Event::Panel(panel("", "eski", true).into()));
    assert!(app.sent().is_empty());
    input.update_in(app.cx, |input, window, cx| input.replace_text_in_range(None, "日本", window, cx));
    app.cx.simulate_keystrokes("enter");
    assert_eq!(app.sent(), ["text:ownLine=日本"]);
}

#[gpui::test]
fn partial_files_still_open_every_page(cx: &mut TestAppContext) {
    let mut app = App::open(Page::Stats, cx);
    let range = r#""ranges":[{"id":"30","count":30},{"id":"all","count":1000000000}]"#;
    for json in [
        "{}".to_owned(),
        format!(r#"{{"daily":{{{range}}}}}"#),
        format!(
            r#"{{"daily":{{{range},"days":[{{"tokens":5}},{{}}]}},"days":{{"cells":[{{"shade":99}}]}},"hours":{{"busiest":7}}}}"#
        ),
        format!(
            r#"{{"daily":{{{range}}},"days":{{"cells":[{{}},{{}}],"months":[{{"column":50}}]}},"hours":{{"bars":[{{}}]}},"week":{{"rows":[[],["a"]]}}}}"#
        ),
    ] {
        app.answer(Event::Stats(parse_stats(&json).unwrap().into()));
        app.rest();
        app.cx.simulate_keystrokes("tab tab tab tab tab tab tab left home up");
        app.rest();
    }
    app.answer(Event::Panel(Box::default()));
    for page in Page::ALL {
        app.view.clone().update_in(app.cx, |v, window, cx| v.open(page, window, cx));
        app.rest();
    }
}

#[gpui::test]
fn a_change_of_page_leaves_the_card_alone(cx: &mut TestAppContext) {
    let mut app = App::open(Page::Card, cx);
    app.rest();
    let stage = |app: &App| {
        let picture = app.view.read_with(app.cx, |v, _| v.screens[0].borrow()[0].clone());
        (picture.bounds, picture.opacity)
    };
    let before = stage(&app);
    assert_eq!(before.1, 0.5, "dimmed while Discord is waited for");
    for page in [Page::Stats, Page::Animations, Page::Settings, Page::Card] {
        app.view.clone().update_in(app.cx, |v, window, cx| v.open(page, window, cx));
        for _ in 0..20 {
            app.cx.executor().advance_clock(FRAME);
            app.cx.run_until_parked();
            app.cx.update(|window, cx| window.simulate_next_frame(cx));
            assert_eq!(stage(&app), before, "{}", page.name());
        }
    }
}

#[gpui::test]
fn the_picture_gives_way_in_a_low_window(cx: &mut TestAppContext) {
    let mut app = App::open(Page::Card, cx);
    let long = "Çok uzun bir metin ".repeat(7);
    let mut card = panel(&long, "", true);
    (card.discord.details, card.discord.state) = (long.clone(), long);
    app.answer(Event::Panel(card.into()));
    for (width, height) in [(960., 680.), (720., 480.)] {
        app.cx.simulate_resize(size(px(width), px(height)));
        app.rest();
        let picture = app.view.read_with(app.cx, |v, _| v.screens[0].borrow()[0].bounds);
        assert!(picture.size.width >= px(72.), "{picture:?}");
        let switch = app.cx.debug_bounds("show").unwrap();
        assert!(switch.bottom() < px(height) && switch.top() > picture.bottom(), "{switch:?}");
    }
}

#[gpui::test]
fn the_checks_follow_the_language(cx: &mut TestAppContext) {
    let mut app = App::open(Page::Settings, cx);
    let speak = |app: &mut App, lang: &str| {
        let mut panel = panel("", "", true);
        panel.lang = lang.into();
        app.answer(Event::Panel(panel.into()));
    };
    let checks =
        |name: &str| Event::Checks(crate::model::parse_checks(&json!([{ "ok": true, "name": name }]).to_string()));
    let names =
        |app: &App| app.view.read_with(app.cx, |v, _| v.checks.list.iter().map(|c| c.name.clone()).collect::<Vec<_>>());
    // The language changes while the first round is still on its way.
    speak(&mut app, "en");
    app.sent();
    app.answer(checks("Ayar dosyası"));
    assert!(names(&app).is_empty(), "an answer in the old language is not shown");
    assert_eq!(app.sent(), ["doctor"]);
    app.answer(checks("Settings file"));
    assert_eq!(names(&app), ["Settings file"]);
    // And once the list is there.
    speak(&mut app, "tr");
    assert!(names(&app).is_empty());
    assert_eq!(app.sent(), ["app", "doctor"]);
    app.answer(checks("Ayar dosyası"));
    assert_eq!(names(&app), ["Ayar dosyası"]);
    // On another page the list waits for the next visit.
    app.view.clone().update_in(app.cx, |v, window, cx| v.open(Page::Card, window, cx));
    speak(&mut app, "en");
    assert_eq!(app.sent(), ["app"]);
    app.view.clone().update_in(app.cx, |v, window, cx| v.open(Page::Settings, window, cx));
    assert_eq!(app.sent(), ["doctor"]);
}
