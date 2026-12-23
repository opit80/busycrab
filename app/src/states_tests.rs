//! The preview of every state: what is shown, what a change sends, and what never gets lost.
use crate::Page;
use crate::arrange_tests::with;
use crate::layout::HIDDEN;
use crate::service::Event;
use crate::states::Facet;
use crate::tests::{App, preview};
use crate::view::ARMED;
use gpui::{Modifiers, TestAppContext, px, size};
use serde_json::{Value, json};
use std::time::Duration;

/// Longer than the service may take to answer.
const LATE: Duration = Duration::from_secs(10);

/// With the settings of one state in front.
fn open<'a>(page: Page, current: Option<&str>, cx: &'a mut TestAppContext) -> App<'a> {
    let mut app = open_general(page, current, cx);
    app.view.clone().update_in(app.cx, |v, window, cx| v.scope(true, window, cx));
    app.rest();
    app
}

fn open_general<'a>(page: Page, current: Option<&str>, cx: &'a mut TestAppContext) -> App<'a> {
    let mut app = App::start(Some(page), preview(current, |_| {}), cx);
    app.cx.simulate_resize(size(px(1060.), px(700.)));
    app.rest();
    app.sent();
    app
}

/// The general card with these lines; tokens are switched on once there are more than three.
fn general(lines: &[&str]) -> Event {
    let mut news = preview(Some("coding"), |_| {});
    let state = news.preview.general.as_mut().unwrap();
    state.lines = lines.iter().map(|l| l.to_string()).collect();
    state.parts[1].checked = lines.len() > 3;
    state.parts[1].at = lines.iter().position(|l| *l == "new");
    news.chips.items[1].checked = lines.len() > 3;
    Event::Panel(news.into())
}

impl App<'_> {
    fn news(&mut self, current: Option<&str>, change: impl FnOnce(&mut Value)) {
        self.answer(Event::Panel(preview(current, change).into()));
        self.rest();
    }

    fn state(&self) -> String {
        self.see(|v| v.states.id.clone())
    }

    fn pick(&mut self, id: &str) {
        self.view.clone().update_in(self.cx, |v, window, cx| v.pick(id, window, cx));
        self.rest();
    }

    fn facet(&mut self, facet: Facet) {
        self.view.update(self.cx, |v, cx| {
            v.states.facet = facet;
            cx.notify();
        });
        self.rest();
    }

    fn wait(&mut self, time: Duration) {
        self.cx.executor().advance_clock(time);
        self.rest();
    }
}

#[gpui::test]
fn the_preview_goes_with_the_card_until_a_state_is_picked(cx: &mut TestAppContext) {
    let mut app = open(Page::Card, None, cx);
    assert_eq!(app.state(), "coding", "without a card");
    app.news(Some("team"), |_| {});
    assert_eq!(app.state(), "team");
    app.news(None, |_| {});
    assert_eq!(app.state(), "team", "Claude was closed meanwhile");
    app.click_on("pick-thinking");
    app.rest();
    app.news(Some("coding"), |_| {});
    app.cx.simulate_keystrokes("ctrl-3");
    app.cx.simulate_keystrokes("ctrl-1");
    assert_eq!(app.state(), "thinking");
    assert!(!app.sent().iter().any(|c| c.starts_with("state")), "looking changes nothing");
}

#[gpui::test]
fn the_card_never_takes_the_state_away_from_the_user(cx: &mut TestAppContext) {
    let mut app = open(Page::Card, Some("coding"), cx);
    let switch = app.cx.debug_bounds("state-shown").unwrap().center();
    app.cx.simulate_mouse_move(switch, None, Modifiers::default());
    app.news(Some("team"), |_| {});
    assert_eq!(app.state(), "coding", "the pointer is over its settings");
    app.cx.simulate_mouse_move(gpui::point(px(5.), px(5.)), None, Modifiers::default());
    app.news(Some("idle"), |_| {});
    assert_eq!(app.state(), "idle");

    app.facet(Facet::Words);
    app.focus("text:idle");
    app.cx.simulate_input("Zzz");
    app.news(Some("coding"), |_| {});
    assert_eq!((app.state().as_str(), app.text("text:idle").as_str()), ("idle", "Zzz"));
    app.pick("team");
    assert_eq!(app.sent(), ["text:idle=Zzz"], "the text goes along when another state is picked");
}

#[gpui::test]
fn the_picker_follows_the_arrow_keys(cx: &mut TestAppContext) {
    let mut app = open(Page::Card, Some("coding"), cx);
    app.click_on("pick-coding");
    app.cx.simulate_keystrokes("right");
    app.rest();
    assert_eq!(app.state(), "team");
    app.cx.simulate_keystrokes("home");
    app.rest();
    assert_eq!(app.state(), "thinking");
}

#[gpui::test]
fn a_change_shows_at_once_and_the_service_has_the_last_word(cx: &mut TestAppContext) {
    let mut app = open(Page::Card, Some("coding"), cx);
    let look = |app: &App| {
        app.see(|v| {
            let s = v.state().unwrap();
            (s.shown.checked, s.picture.clone(), s.art.clone(), s.costume.clone())
        })
    };
    app.click_on("state-shown");
    app.view.clone().update(app.cx, |v, cx| {
        v.choose("art", "team", cx);
        v.choose("costume", "opus", cx);
    });
    let changed = (false, "team".into(), "snow/team.gif".into(), "opus".into());
    assert_eq!(look(&app), changed);
    assert_eq!(app.sent(), ["state:coding:shown", "state:coding:art:team", "state:coding:costume:opus"]);
    app.news(Some("coding"), |s| s[1]["custom"] = json!(true));
    assert_eq!(look(&app), changed, "older news does not take it back");
    app.answer(Event::Idle);
    app.wait(LATE);
    assert_eq!(look(&app), (true, "coding".into(), "snow/coding.gif".into(), "general".into()));
}

#[gpui::test]
fn a_text_is_the_same_on_both_pages(cx: &mut TestAppContext) {
    let mut app = open(Page::Card, Some("coding"), cx);
    app.facet(Facet::Words);
    app.focus("text:coding");
    app.cx.simulate_input("Yengeç");
    let typed = app.view.read_with(app.cx, |v, cx| v.typed(&v.state().unwrap().text, cx));
    assert_eq!(typed.as_deref(), Some("Yengeç"), "the card says it while it is typed");
    app.cx.simulate_keystrokes("ctrl-2");
    assert_eq!((app.text("coding").as_str(), app.sent()), ("Yengeç", vec!["text:coding=Yengeç".into()]));
    app.focus("coding");
    app.cx.simulate_input("!");
    app.cx.simulate_keystrokes("ctrl-1");
    let (here, there) = (app.text("text:coding"), app.text("coding"));
    assert_eq!(here, there);
    assert_eq!(app.sent(), [format!("text:coding={here}")], "sent once");
    app.focus("state:coding:ownLine");
    app.cx.simulate_input("{model}");
    app.cx.simulate_keystrokes("enter");
    assert_eq!(app.sent(), ["state:coding:ownLine={model}"]);
    assert_eq!(app.text("ownLine"), "", "the general one stays");
}

#[gpui::test]
fn placeholders_go_into_the_field_used_last(cx: &mut TestAppContext) {
    let mut app = open(Page::Card, Some("team"), cx);
    app.facet(Facet::Words);
    assert!(app.cx.debug_bounds("state-{n}").is_none());
    app.click_on("state-{rank}");
    assert_eq!(app.text("state:team:ownLine"), "{rank}");
    app.focus("text:team");
    app.rest();
    app.click_on("state-{n}");
    assert_eq!(app.text("text:team"), "{n}", "only this text knows how many there are");
}

#[gpui::test]
fn a_state_is_reset_with_two_presses(cx: &mut TestAppContext) {
    let mut app = open(Page::Card, Some("coding"), cx);
    let custom = |s: &mut Value| {
        s[1]["custom"] = json!(true);
        s[1]["picture"] = json!("team");
        s[1]["text"]["value"] = json!("mine");
        s[1]["ownLine"]["value"] = json!("line");
    };
    app.click_on("state-reset");
    assert!(app.see(|v| v.armed(crate::view::Reset::State).is_none()), "nothing to reset");
    app.news(Some("coding"), custom);
    app.click_on("state-reset");
    app.pick("team");
    app.pick("coding");
    app.click_on("state-reset");
    assert!(app.sent().is_empty(), "another state in between takes the first press back");
    app.cx.executor().advance_clock(ARMED / 4);
    app.click_on("state-reset");
    assert_eq!(app.sent(), ["state:coding:reset"]);
    let now = app.see(|v| v.state().map(|s| (s.custom, s.picture.clone())).unwrap());
    assert_eq!(now, (false, "coding".into()));
    app.news(Some("coding"), custom);
    assert_eq!((app.text("text:coding"), app.text("state:coding:ownLine")), (String::new(), String::new()));
}

#[gpui::test]
fn the_lines_take_turns(cx: &mut TestAppContext) {
    let mut app = open(Page::Card, Some("coding"), cx);
    let line = |app: &App| app.see(|v| v.states.line);
    app.wait(Duration::from_secs(21));
    assert_eq!(line(&app), 1);
    app.view.clone().update(app.cx, |v, cx| v.step(2, cx));
    app.wait(Duration::from_secs(15));
    assert_eq!(line(&app), 2, "a chosen one stays its full time");
    app.wait(Duration::from_secs(6));
    assert_eq!(line(&app), 0);
    app.facet(Facet::Parts);
    app.click_on("part-showModel");
    app.news(Some("coding"), |s| s[1]["lines"] = json!(["one", "two", "new", "three"]));
    assert_eq!(line(&app), 2, "what was switched on is on show");
}

#[gpui::test]
fn a_picture_leads_to_its_state(cx: &mut TestAppContext) {
    let mut app = open(Page::Animations, Some("idle"), cx);
    app.click_on("film-coding");
    app.rest();
    assert!(app.page() == Page::Card && app.state() == "coding");

    let mut news = with(|l| {
        l.put("preview", "stats", 5);
    });
    news.preview = preview(None, |_| {}).preview;
    app.answer(Event::Panel(news.clone().into()));
    app.cx.simulate_keystrokes("ctrl-2");
    app.rest();
    app.click_on("film-idle");
    app.rest();
    assert!(app.page() == Page::Stats && app.state() == "idle");

    news.layout.put("preview", HIDDEN, 0);
    app.answer(Event::Panel(news.into()));
    app.cx.simulate_keystrokes("ctrl-2");
    app.rest();
    assert!(app.cx.debug_bounds("film-idle").is_none(), "nowhere to go");
}

#[gpui::test]
fn every_group_of_settings_and_an_older_service(cx: &mut TestAppContext) {
    let mut app = open(Page::Card, Some("coding"), cx);
    for (width, height) in [(1060., 700.), (720., 480.), (1700., 900.)] {
        app.cx.simulate_resize(size(px(width), px(height)));
        for facet in [Facet::Parts, Facet::Picture, Facet::Words] {
            app.facet(facet);
        }
    }
    app.news(Some("coding"), |s| (s[1]["lines"], s[1]["parts"]) = (json!([]), json!([])));
    app.answer(Event::Panel(crate::tests::panel("", "", true).into()));
    app.rest();
    assert!(app.cx.debug_bounds("pick-coding").is_none() && app.page() == Page::Card);
    app.news(None, |_| {});
    assert_eq!(app.state(), "coding");
}

#[gpui::test]
fn the_window_is_arranged_from_the_settings(cx: &mut TestAppContext) {
    let mut app = open(Page::Card, None, cx);
    let button = |app: &mut App| app.cx.debug_bounds("arrange").is_some();
    let tab = app.place("tab-settings");
    assert!(!button(&mut app));
    app.cx.simulate_keystrokes("ctrl-4");
    app.rest();
    assert!(button(&mut app) && app.place("tab-settings") == tab, "the tabs keep their places");
    app.click_on("arrange");
    app.cx.simulate_keystrokes("ctrl-3");
    app.rest();
    assert!(button(&mut app) && app.see(|v| v.arrange.on), "it can be ended on every page");
    app.click_on("arrange");
    app.rest();
    assert!(!button(&mut app) && !app.see(|v| v.arrange.on) && app.page() == Page::Stats);
    app.cx.simulate_keystrokes("ctrl-1");
    assert!(app.page() == Page::Card, "the keyboard is not lost with the button");
}

#[gpui::test]
fn the_page_opens_with_the_settings_for_every_state(cx: &mut TestAppContext) {
    let mut app = open_general(Page::Card, Some("coding"), cx);
    let shown = |app: &App| app.see(|v| v.state().unwrap().id.clone());
    assert_eq!(shown(&app), "general");
    assert!(app.cx.debug_bounds("pick-coding").is_none() && app.cx.debug_bounds("state-shown").is_none());
    app.news(Some("team"), |_| {});
    assert_eq!(shown(&app), "general", "what Claude does changes nothing here");
    app.click_on("scope-one");
    app.rest();
    assert_eq!(shown(&app), "team", "the state on Discord comes first");
    assert!(app.cx.debug_bounds("pick-coding").is_some() && app.cx.debug_bounds("state-shown").is_some());
    app.click_on("scope-all");
    app.rest();
    assert_eq!(shown(&app), "general");
    assert!(app.sent().is_empty(), "looking changes nothing");
}

#[gpui::test]
fn what_is_switched_on_opens_on_the_card(cx: &mut TestAppContext) {
    let mut app = open_general(Page::Card, Some("coding"), cx);
    let line = |app: &App| app.see(|v| (v.states.line, v.states.opened));
    app.answer(general(&["one", "two", "three", "grown"]));
    app.rest();
    assert_eq!(line(&app), (0, 0), "nobody has asked for that one");
    app.answer(general(&["one", "two", "three"]));
    app.click_on("part-showTokens");
    assert_eq!(app.sent(), ["showTokens"]);
    let on = app.see(|v| (v.panel.as_ref().unwrap().chips.items[1].checked, v.state().unwrap().parts[1].checked));
    assert_eq!(on, (true, true), "the switch is on everywhere at once");
    app.wait(Duration::from_secs(15));
    app.answer(general(&["one", "two", "new", "three"]));
    app.rest();
    assert_eq!(line(&app), (2, 1));
    app.wait(Duration::from_secs(15));
    assert_eq!(line(&app).0, 2, "it stays its full time");
}

#[gpui::test]
fn the_card_turns_with_arrows_a_drag_and_the_wheel(cx: &mut TestAppContext) {
    use gpui::{MouseButton, ScrollDelta, ScrollEvent, point};
    let mut app = open_general(Page::Card, None, cx);
    let line = |app: &App| app.see(|v| v.states.line);
    app.click_on("line-back");
    assert_eq!(line(&app), 2, "from the first to the last");
    app.click_on("line-next");
    app.click_on("line-next");
    assert_eq!(line(&app), 1);

    let card = app.cx.debug_bounds("card-lines").unwrap().center();
    let none = Modifiers::default();
    let drag = |app: &mut App, by: f32| {
        app.cx.simulate_mouse_move(card, None, none);
        app.cx.simulate_mouse_down(card, MouseButton::Left, none);
        // Out of the card and the window, too.
        app.cx.simulate_mouse_move(card + point(px(by), px(4.)), MouseButton::Left, none);
        app.cx.run_until_parked();
        let pulled = app.see(|v| v.pulled());
        app.cx.simulate_mouse_up(card + point(px(by), px(4.)), MouseButton::Left, none);
        app.rest();
        assert!(app.see(|v| v.pulled().is_none()));
        pulled
    };
    assert_eq!(drag(&mut app, -12.), Some(px(-12.)));
    assert_eq!(line(&app), 1, "too short");
    drag(&mut app, -90.);
    assert_eq!(line(&app), 2, "to the left comes the next one");
    drag(&mut app, 700.);
    assert_eq!(line(&app), 1);

    let roll = |app: &mut App, name: &'static str, x: f32, y: f32| {
        let position = app.cx.debug_bounds(name).unwrap().center();
        let delta = ScrollDelta::Pixels(point(px(x), px(y)));
        app.cx.simulate_mouse_move(position, None, none);
        app.cx.simulate_event(ScrollEvent { position, delta, ..Default::default() });
        app.cx.run_until_parked();
    };
    let pause = Duration::from_millis(800);
    roll(&mut app, "card-lines", -40., 3.);
    assert_eq!(line(&app), 2);
    roll(&mut app, "card-lines", -40., 3.);
    assert_eq!(line(&app), 2, "still the same stroke of two fingers");
    app.wait(pause);
    roll(&mut app, "card-lines", 0., -60.);
    assert_eq!(line(&app), 2, "upright it scrolls the page");
    app.wait(pause);
    roll(&mut app, "line-pages", 0., -60.);
    assert_eq!(line(&app), 0, "but not over the marks");
    assert!(app.sent().is_empty());
}

#[gpui::test]
fn a_single_line_has_nothing_to_turn(cx: &mut TestAppContext) {
    let mut app = open_general(Page::Card, None, cx);
    app.answer(general(&["one"]));
    app.rest();
    assert!(app.cx.debug_bounds("line-next").is_none());
    let card = app.cx.debug_bounds("card-lines").unwrap().center();
    app.cx.simulate_mouse_down(card, gpui::MouseButton::Left, Modifiers::default());
    assert!(app.see(|v| v.pulled().is_none()));
}

#[gpui::test]
fn a_line_that_has_opened_lights_up_only_once(cx: &mut TestAppContext) {
    let mut app = open_general(Page::Card, None, cx);
    let lit = |app: &mut App| app.view.clone().update(app.cx, |v, cx| v.just_opened(cx));
    assert_eq!(lit(&mut app), 0);
    app.answer(general(&["one", "two", "three"]));
    app.click_on("part-showTokens");
    app.answer(general(&["one", "two", "new", "three"]));
    assert_eq!(lit(&mut app), 1);
    app.wait(Duration::from_secs(3));
    assert_eq!(lit(&mut app), 0, "coming back to the page later does not repeat it");
}

#[gpui::test]
fn a_switch_without_effect_does_not_turn_the_page_later(cx: &mut TestAppContext) {
    let mut app = open_general(Page::Card, None, cx);
    app.answer(general(&["one", "two", "three"]));
    app.click_on("part-showTokens");
    app.answer(Event::Idle);
    app.wait(LATE);
    let line = app.see(|v| v.states.line);
    app.answer(general(&["one", "two", "three", "live"]));
    app.rest();
    assert_eq!(app.see(|v| (v.states.line, v.states.opened)), (line, 0), "the live card has changed by itself");
}

#[gpui::test]
fn both_choices_share_one_place(cx: &mut TestAppContext) {
    let mut app = open_general(Page::Card, Some("coding"), cx);
    let places = |app: &mut App| {
        ["scope-all", "card-lines", "line-next", "part-showModel"].map(|id| app.cx.debug_bounds(id).unwrap())
    };
    let every = places(&mut app);
    app.click_on("scope-one");
    app.rest();
    assert_eq!(places(&mut app), every, "nothing moves from one to the other");
    let (card, pick) = (every[1], app.cx.debug_bounds("pick-coding").unwrap());
    assert!(pick.top() > card.bottom() && pick.right() <= card.right(), "the states are below the card");
}
