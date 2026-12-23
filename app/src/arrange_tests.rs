//! Arranging the window with the pointer and with the keyboard.
use crate::Page;
use crate::arrange::{OPENS, Phase, chip, tab};
use crate::layout::{HIDDEN, SIDE};
use crate::model::Layout;
use crate::service::Event;
use crate::tests::{App, panel};
use crate::view::{ARMED, Busycrab};
use gpui::{
    Bounds, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, Pixels, Point, TestAppContext, point, px, size,
};
use std::time::Duration;

const NONE: Modifiers = Modifiers { control: false, alt: false, shift: false, platform: false, function: false };

impl App<'_> {
    fn arranging(page: Page, cx: &mut TestAppContext) -> App<'_> {
        let mut app = App::open(Page::Settings, cx);
        app.rest();
        app.cx.simulate_resize(size(px(1060.), px(700.)));
        app.rest();
        app.click_on("arrange");
        app.rest();
        app.view.clone().update_in(app.cx, |v, window, cx| v.open(page, window, cx));
        app.rest();
        assert!(app.see(|v| v.arrange.on));
        app.sent();
        app
    }

    pub fn see<R>(&self, look: impl FnOnce(&Busycrab) -> R) -> R {
        self.view.read_with(self.cx, |v, _| look(v))
    }

    pub fn click_on(&mut self, name: &'static str) {
        let place = self.cx.debug_bounds(name).unwrap_or_else(|| panic!("no {name}"));
        self.cx.simulate_click(place.center(), NONE);
    }

    pub fn place(&self, name: &str) -> Bounds<Pixels> {
        self.see(|v| v.arrange.places.borrow().get(name).copied()).unwrap_or_else(|| panic!("{name} has no place"))
    }

    /// Where the frame of a block can be taken without hitting anything else.
    fn edge(&self, id: &str) -> Point<Pixels> {
        let b = self.place(id);
        point(b.left() + px(30.), b.top() + px(4.))
    }

    fn down(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_move(at, None, NONE);
        self.cx.simulate_mouse_down(at, MouseButton::Left, NONE);
    }

    fn to(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_move(at, MouseButton::Left, NONE);
        self.cx.run_until_parked();
    }

    fn up(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_up(at, MouseButton::Left, NONE);
        self.rest();
    }

    fn ids(&self, place: &str) -> Vec<String> {
        self.see(|v| v.layout.at(place).map(|b| b.id.clone()).collect())
    }

    fn pages(&self) -> Vec<Page> {
        self.see(|v| v.layout.shown().collect())
    }

    fn focus_on(&mut self, id: &str) {
        let focus = self.see(|v| v.arrange.focus[id].clone());
        self.cx.update(|window, cx| focus.focus(window, cx));
        self.cx.run_until_parked();
    }

    /// A whole press on a focused button.
    fn enter(&mut self) {
        let keystroke = Keystroke::parse("enter").unwrap();
        self.cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        self.cx.simulate_event(KeyUpEvent { keystroke });
        self.rest();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.rest();
    }

    /// One change, one command, and it says what is on the screen.
    fn sent_once(&self) {
        let sent = self.sent().into_iter().filter(|c| c != "app").collect::<Vec<_>>();
        assert_eq!(sent, [self.see(|v| v.layout.command())]);
    }
}

pub fn with(change: impl FnOnce(&mut Layout)) -> crate::model::Panel {
    let mut panel = panel("", "", true);
    change(&mut panel.layout);
    panel
}

#[gpui::test]
fn a_block_is_dragged_to_another_position(cx: &mut TestAppContext) {
    let mut app = App::arranging(Page::Card, cx);
    let start = app.edge("tone");
    app.down(start);
    app.to(start + point(px(2.), px(1.)));
    assert!(app.see(|v| v.held().is_none()), "a small slip is still a click");
    let look = app.place("look");
    app.to(point(start.x, look.bottom() - px(3.)));
    assert_eq!(app.ids("card"), ["preview", "lines", "look", "tone", "title", "own"], "the others make room at once");
    assert!(app.sent().is_empty(), "nothing is sent before the drop");

    app.answer(Event::Panel(with(|l| assert!(l.put("tone", HIDDEN, 0) && l.put("own", "card", 0))).into()));
    assert_eq!(
        app.ids("card"),
        ["preview", "lines", "look", "tone", "title", "own"],
        "news waits until the hand is empty"
    );
    assert!(app.see(|v| v.held().is_some()));

    app.up(point(start.x, look.bottom() - px(3.)));
    assert_eq!(app.ids("card"), ["preview", "lines", "look", "tone", "title", "own"]);
    assert!(app.see(|v| v.arrange.hand.is_none()), "it has landed");
    app.sent_once();
    app.answer(Event::Panel(panel("later", "", true).into()));
    assert_eq!(app.ids("card")[2], "look", "older news does not undo it");
    app.answer(Event::Idle);
    app.answer(Event::Panel(panel("last", "", true).into()));
    app.cx.executor().advance_clock(Duration::from_secs(2));
    app.cx.run_until_parked();
    assert_eq!(app.ids("card")[2], "tone", "the service has the last word");
}

#[gpui::test]
fn a_drop_on_nothing_changes_nothing(cx: &mut TestAppContext) {
    let mut app = App::arranging(Page::Card, cx);
    let before = app.see(|v| v.layout.clone());
    let start = app.edge("title");
    // Outside the window; over the column, which is too narrow for it; and with Escape.
    for end in [point(px(-80.), px(300.)), point(px(150.), px(400.)), point(px(600.), px(75.))] {
        app.down(start);
        app.to(point(px(600.), px(75.)));
        assert_eq!(app.ids("card")[0], "title");
        app.to(end);
        if end.x == px(600.) {
            app.cx.simulate_keystrokes("escape");
        }
        app.up(end);
        assert!(app.see(|v| v.layout == before), "{end:?}");
        assert!(app.see(|v| v.arrange.on && v.arrange.hand.is_none()), "one Escape, one step back");
    }
    assert!(app.sent().is_empty());
    // The button came up where no window saw it.
    app.down(start);
    app.to(point(px(600.), px(75.)));
    app.cx.simulate_mouse_move(point(px(600.), px(76.)), None, NONE);
    app.rest();
    assert_eq!(app.ids("card")[0], "title");
    app.sent_once();
}

#[gpui::test]
fn a_block_goes_through_a_tab_to_another_page(cx: &mut TestAppContext) {
    let mut app = App::arranging(Page::Card, cx);
    let stats = app.place(&tab("stats")).center();
    app.down(app.edge("tone"));
    app.to(stats);
    assert_eq!(app.page(), Page::Card, "not while it only passes");
    app.cx.executor().advance_clock(OPENS + Duration::from_millis(20));
    app.cx.run_until_parked();
    assert_eq!(app.page(), Page::Stats);
    app.rest();
    let below = app.place("daily").bottom() - px(5.);
    app.to(point(stats.x, below));
    app.up(point(stats.x, below));
    assert_eq!(app.ids("stats")[..2], ["daily", "tone"]);
    app.sent_once();

    // Dropped on a tab at once.
    app.down(app.edge("tone") + point(px(0.), px(0.)));
    let animations = app.place(&tab("animations")).center();
    app.to(animations);
    app.up(animations);
    assert_eq!((app.page(), app.ids("animations")), (Page::Animations, vec!["tone".into(), "scenes".into()]));
    app.sent_once();

    // What keeps its page goes nowhere else.
    app.down(app.edge("scenes"));
    app.to(stats);
    app.cx.executor().advance_clock(OPENS * 2);
    app.cx.run_until_parked();
    app.up(stats);
    assert_eq!((app.page(), app.sent().len()), (Page::Animations, 0));
}

#[gpui::test]
fn small_blocks_fit_the_column(cx: &mut TestAppContext) {
    let mut app = App::arranging(Page::Stats, cx);
    let bottom = app.place("rank").center() + point(px(0.), px(20.));
    app.down(app.edge("models"));
    app.to(bottom);
    app.up(bottom);
    assert_eq!(app.ids(SIDE), ["status", "calendar", "numbers", "rank", "models"]);
    app.sent_once();
    let page = app.place("daily").origin + point(px(200.), px(10.));
    app.down(app.edge("status"));
    app.to(page);
    app.up(page);
    assert_eq!(app.ids("stats")[0], "status");
    app.sent_once();
}

#[gpui::test]
fn hidden_blocks_wait_in_the_tray(cx: &mut TestAppContext) {
    let mut app = App::arranging(Page::Card, cx);
    app.click_on("hide-tone");
    app.rest();
    assert_eq!(app.ids(HIDDEN), ["tone"]);
    app.sent_once();
    app.cx.simulate_click(app.place(&chip("tone")).center(), NONE);
    app.rest();
    assert_eq!(app.ids("card")[2], "tone", "back where it was");
    app.sent_once();

    let tray = app.place("tray").center();
    app.down(app.edge("tone"));
    app.to(tray);
    app.up(tray);
    assert_eq!(app.ids(HIDDEN), ["tone"]);
    app.sent_once();
    // Out of the tray by a drag.
    let top = app.place("lines").origin + point(px(200.), px(3.));
    app.down(app.place(&chip("tone")).center());
    app.to(top);
    app.up(top);
    assert_eq!(app.ids("card")[1], "tone");
    app.sent_once();
}

#[gpui::test]
fn two_halves_stand_side_by_side(cx: &mut TestAppContext) {
    let mut app = App::arranging(Page::Card, cx);
    app.click_on("width-tone");
    app.rest();
    app.sent_once();
    app.click_on("width-look");
    app.rest();
    app.sent_once();
    let (tone, look) = (app.place("tone"), app.place("look"));
    assert_eq!((tone.top(), tone.size.width), (look.top(), look.size.width));
    assert!(look.left() > tone.right());
    // Side by side the pointer passes them sideways.
    let right = point(look.right() - px(20.), look.center().y);
    app.down(app.edge("tone"));
    app.to(right);
    app.up(right);
    assert_eq!(app.ids("card")[2..4], ["look", "tone"]);
    app.sent_once();
    // Too narrow for two.
    app.cx.simulate_resize(size(px(720.), px(480.)));
    app.rest();
    assert!(app.place("tone").top() > app.place("look").bottom());
    assert!(app.see(|v| v.layout.block("tone").unwrap().half), "it is only drawn that way");
}

#[gpui::test]
fn tabs_change_places_and_hide(cx: &mut TestAppContext) {
    let mut app = App::arranging(Page::Card, cx);
    let end = app.place(&tab("settings"));
    let end = point(end.right() + px(30.), end.center().y);
    app.down(app.place(&tab("card")).center());
    app.to(end);
    app.up(end);
    assert_eq!(app.pages(), [Page::Animations, Page::Stats, Page::Settings, Page::Card]);
    app.sent_once();
    app.keys("ctrl-2");
    assert_eq!(app.page(), Page::Stats, "the numbers follow the order");
    app.cx.simulate_click(app.place(&tab("card")).center(), NONE);
    assert_eq!(app.page(), Page::Card, "a click still opens the page");
    app.rest();

    app.click_on("hide-card");
    app.rest();
    assert_eq!((app.pages().len(), app.page()), (3, Page::Animations), "the first page takes over");
    for page in ["hide-animations", "hide-stats"] {
        app.click_on(page);
        app.rest();
    }
    assert_eq!((app.pages(), app.page()), (vec![Page::Settings], Page::Settings));
    assert!(app.cx.debug_bounds("hide-settings").is_none());
    app.keys("escape ctrl-1 ctrl-2");
    assert_eq!(app.page(), Page::Settings);
    app.answer(Event::Open(Some(Page::Stats)));
    assert_eq!(app.page(), Page::Settings, "a hidden page has no way out");
}

#[gpui::test]
fn the_first_visible_page_opens(cx: &mut TestAppContext) {
    let first = with(|l| assert!(l.put_tab("stats", Some(0)) && l.put_tab("card", None)));
    let app = App::start(None, first, cx);
    assert_eq!(app.page(), Page::Stats);
}

#[gpui::test]
fn a_page_asked_for_opens_unless_it_is_hidden(cx: &mut TestAppContext) {
    let first = with(|l| assert!(l.put_tab("stats", Some(0)) && l.put_tab("card", None)));
    let mut app = App::start(Some(Page::Settings), first.clone(), cx);
    assert_eq!(app.page(), Page::Settings);
    app.rest();
    let mut hidden = first;
    hidden.layout.put_tab("animations", None);
    app.view.clone().update_in(app.cx, |v, window, cx| v.open(Page::Animations, window, cx));
    app.answer(Event::Panel(hidden.into()));
    assert_eq!(app.page(), Page::Stats);
}

#[gpui::test]
fn everything_works_with_the_keyboard(cx: &mut TestAppContext) {
    let mut app = App::arranging(Page::Card, cx);
    app.focus_on("tone");
    app.keys("down");
    assert_eq!(app.ids("card"), ["preview", "lines", "look", "tone", "title", "own"]);
    app.sent_once();
    app.keys("up up up up");
    assert_eq!(app.ids("card")[0], "tone");
    assert_eq!(app.sent().len(), 3, "at the top there is nothing left to do");
    app.keys("ctrl-right ctrl-right");
    assert_eq!((app.page(), app.ids("stats")[0].as_str()), (Page::Stats, "tone"));
    app.keys("ctrl-left ctrl-left ctrl-left");
    assert_eq!((app.page(), app.ids("card")[0].as_str()), (Page::Card, "tone"), "too wide for the column");
    app.sent();
    // Its width and its way out are the next two stops.
    app.keys("tab");
    app.enter();
    assert!(app.see(|v| v.layout.block("tone").unwrap().half));
    app.sent_once();
    app.keys("tab");
    app.enter();
    assert_eq!(app.ids(HIDDEN), ["tone"]);
    app.sent_once();
    app.focus_on("tone");
    app.keys("enter");
    assert_eq!(app.ids("card")[0], "tone");
    app.sent_once();
    app.keys("delete");
    assert_eq!(app.ids(HIDDEN), ["tone"]);
    app.sent_once();
    app.keys("down");
    assert_eq!(app.ids("card")[..2], ["lines", "preview"], "the next one has the keyboard now");
    app.sent_once();

    app.focus_on("numbers");
    app.keys("ctrl-right");
    assert_eq!((app.ids(SIDE).len(), app.ids("card")[0].as_str()), (3, "numbers"));
    app.keys("ctrl-left");
    assert_eq!(app.ids(SIDE).last().unwrap(), "numbers");
    app.sent();
    app.focus_on("card");
    app.keys("right");
    assert_eq!(app.pages()[..2], [Page::Animations, Page::Card]);
    app.sent_once();
    app.keys("delete");
    assert_eq!(app.pages().len(), 3);
    app.keys("escape");
    assert!(!app.see(|v| v.arrange.on));
}

#[gpui::test]
fn nothing_inside_a_block_works_meanwhile(cx: &mut TestAppContext) {
    let mut app = App::arranging(Page::Card, cx);
    for id in ["lines", "tone", "title", "own", "status", "calendar"] {
        let b = app.place(id);
        for at in [b.center(), b.origin + point(px(40.), px(50.)), point(b.right() - px(20.), b.center().y)] {
            app.cx.simulate_click(at, NONE);
        }
    }
    app.rest();
    assert!(app.sent().is_empty());
    // The keyboard only stops where something can be arranged.
    for _ in 0..40 {
        app.cx.simulate_keystrokes("tab");
        app.cx.simulate_input("x");
    }
    app.keys("escape");
    assert!(app.sent().is_empty());
    app.see(|v| assert!(v.editors.iter().all(|e| e.saves() == 0)));
}

#[gpui::test]
fn the_default_comes_back_with_a_second_press(cx: &mut TestAppContext) {
    let mut app = App::arranging(Page::Card, cx);
    app.view.clone().update_in(app.cx, |v, window, cx| v.hide("tone", window, cx));
    app.rest();
    assert!(app.see(|v| v.layout.custom));
    app.sent();
    app.click_on("restore");
    assert!(app.sent().is_empty());
    app.cx.executor().advance_clock(ARMED);
    app.cx.run_until_parked();
    app.click_on("restore");
    app.cx.executor().advance_clock(Duration::from_millis(700));
    app.click_on("restore");
    app.rest();
    assert_eq!(app.sent(), ["layout-reset"]);
    assert!(app.see(|v| v.layout.same(&Layout::standard()) && !v.layout.custom));
    app.click_on("restore");
    app.cx.executor().advance_clock(Duration::from_millis(700));
    app.click_on("restore");
    assert!(app.sent().is_empty(), "there is nothing to restore");
}

#[gpui::test]
fn the_page_scrolls_while_something_is_held_near_its_end(cx: &mut TestAppContext) {
    let mut app = App::arranging(Page::Stats, cx);
    let low = app.place("tray").top() - px(6.);
    app.down(app.edge("daily"));
    app.to(point(px(700.), low));
    let frames = app.rest();
    assert!(frames > 20, "{frames} frames");
    assert_eq!(app.ids("stats").last().unwrap(), "daily", "it came past all the others");
    let end = app.see(|v| (v.scroll.offset().y, v.scroll.max_offset().y));
    assert_eq!(end.0, -end.1);
    app.up(point(px(700.), low));
    app.sent_once();
}

#[gpui::test]
fn a_drag_survives_a_new_size_and_needs_no_effects(cx: &mut TestAppContext) {
    let mut app = App::arranging(Page::Card, cx);
    app.cx.update(|_, cx| cx.set_reduce_motion(true));
    app.down(app.edge("lines"));
    app.to(point(px(700.), px(500.)));
    app.cx.simulate_resize(size(px(720.), px(480.)));
    app.rest();
    assert!(app.see(|v| v.held().is_some_and(|h| h.phase == Phase::Held)));
    app.to(point(px(500.), px(200.)));
    app.up(point(px(500.), px(200.)));
    assert!(app.see(|v| v.arrange.hand.is_none()));
    app.sent();
    // Everything in the column: only what is below the switch scrolls.
    app.answer(Event::Idle);
    app.answer(Event::Panel(
        with(|l| {
            for id in ["models", "highlights", "hours", "week"] {
                assert!(l.put(id, SIDE, 99));
            }
        })
        .into(),
    ));
    app.cx.executor().advance_clock(Duration::from_secs(2));
    app.rest();
    let switch = app.cx.debug_bounds("show").unwrap();
    app.see(|v| v.column_scroll.set_offset(point(px(0.), px(-90.))));
    app.view.clone().update(app.cx, |_, cx| cx.notify());
    app.rest();
    assert_eq!(app.cx.debug_bounds("show").unwrap(), switch);
    assert!(app.see(|v| v.column_scroll.max_offset().y) > px(200.));
}

#[gpui::test]
fn an_arrangement_at_rest_draws_nothing(cx: &mut TestAppContext) {
    let mut app = App::arranging(Page::Stats, cx);
    assert_eq!(app.rest(), 0);
    app.keys("escape");
    assert_eq!(app.rest(), 0);
    assert!(app.sent().is_empty());
}
