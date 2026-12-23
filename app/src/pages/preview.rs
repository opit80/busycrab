//! Every state of the card: a picker, the card in the chosen state, and what the user can change for
//! that state alone.
use crate::model::{Named, Panel, Preview, PreviewText, State, Toggle};
use crate::motion::{self, key};
use crate::pages::animations::reset;
use crate::pages::card::{VARIABLES, input, options, tone};
use crate::replica::{Card, Tip};
use crate::screen::{Thing, room};
use crate::states::{Facet, SMALL};
use crate::ui::{self, Choice};
use crate::view::{Busycrab, Reset};
use gpui::{
    App, Context, CursorStyle, Div, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Role, ScrollEvent, SharedString, Window, canvas, div, prelude::*, px, rgb,
};
use std::rc::Rc;

/// The ground the chosen state stands on: all in it is for this state only.
const GROUND: u32 = 0x201f1e;
/// The card and its settings side by side.
const WIDE: Pixels = px(600.);
/// A small picture with some ground around it.
const SMALL_ROOM: Pixels = px(SMALL + 6.);
/// How far the words of a state come from the side it is on in the list.
const WAY: f32 = 10.;

pub fn render(
    view: &Busycrab,
    panel: &Panel,
    width: Pixels,
    window: &mut Window,
    cx: &mut Context<Busycrab>,
) -> Option<Div> {
    let state = view.state()?;
    let stage = stage(view, panel, state, width, window, cx);
    Some(div().flex().flex_col().child(stage))
}

/// What the settings are for: every state, or one of them.
fn scope(alone: bool, preview: &Preview, window: &mut Window, cx: &mut Context<Busycrab>) -> impl IntoElement + use<> {
    let choice = Choice::new("scope", 2, Some(alone.into()), window, cx);
    let items = [("scope-all", &preview.text.all, false), ("scope-one", &preview.text.one, true)];
    let items = items.into_iter().enumerate().map(|(i, (id, label, one))| {
        ui::segment(&choice, i, id, label, window, cx)
            .min_h(px(30.))
            .px(px(14.))
            .on_click(cx.listener(move |this, _, window, cx| this.scope(one, window, cx)))
    });
    let items = items.collect::<Vec<_>>();
    let group = choice.group(ui::segments("scope", &preview.text.preview), 1, ui::CHOSEN, ui::CLEAR);
    div().flex_none().child(group.children(items))
}

/// The states as small pictures; the name of the chosen one stands above them.
fn picker(
    view: &Busycrab,
    preview: &Preview,
    width: Pixels,
    window: &mut Window,
    cx: &mut Context<Busycrab>,
) -> impl IntoElement + use<> {
    let states = &preview.states;
    let columns = (f32::from(width + px(6.)) / f32::from(SMALL_ROOM)).floor().clamp(5., 19.) as usize;
    let chosen = states.iter().position(|s| s.id == view.states.id);
    let ids = states.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
    let pick = cx.listener(move |this, at: &usize, window, cx| this.pick(&ids[*at], window, cx));
    let choice = Choice::new("states", states.len(), chosen, window, cx).even(columns).follows(pick);
    let items = states.iter().enumerate().map(|(i, state)| {
        let id = SharedString::from(format!("pick-{}", state.id));
        let on = state.shown.checked;
        let lit = motion::ease(key(id.clone(), "lit"), if on { 1. } else { 0. }, motion::CALM, window, cx);
        let (item, t, hover) = choice.item(i, id.clone(), &state.label, Role::RadioButton, window, cx);
        let current = preview.current.as_deref() == Some(&*state.id);
        let pick = state.id.clone();
        let label = SharedString::from(state.label.clone());
        let picture = small(view, &id, &state.art, on, chosen == Some(i), window, cx).opacity(0.45 + 0.55 * lit);
        let mut there =
            |channel, on| motion::ease(key(id.clone(), channel), if on { 1. } else { 0. }, motion::CALM, window, cx);
        let marks = Marks {
            custom: there("custom", state.custom),
            current: there("now", current),
            now: preview.text.now.clone().into(),
            ground: t,
        };
        let above = (view.states.small(&state.art).is_some() && !motion::is_still()).then(|| {
            // The moving picture would cover them.
            let marks = marks.clone();
            room(
                &view.screens[1],
                Thing::Element(Rc::new(move || marks.draw().into_any_element())),
                view.entrance(window, cx).1,
            )
        });
        let item = item
            .rounded(px(10.))
            .p(px(3.))
            .size(SMALL_ROOM)
            .bg(ui::veil(ui::CLEAR, ui::FILL_HOVER, hover * (1. - t)))
            .child(div().relative().flex_none().child(picture).child(marks.draw()).children(above))
            .tooltip(move |_, cx| cx.new(|_| Tip(label.clone())).into())
            .on_click(cx.listener(move |this, _, window, cx| this.pick(&pick, window, cx)));
        hovering(id, &state.art, cx).child(item)
    });
    let items = items.collect::<Vec<_>>();
    let group = div().id("states").role(Role::RadioGroup).aria_label(preview.text.preview.clone());
    choice.group(group.mx(px(-3.)).flex().flex_wrap(), columns, ui::CHOSEN, 0).children(items)
}

/// What a small picture of the picker says about its state, each from 0 to 1.
#[derive(Clone)]
struct Marks {
    custom: f32,
    current: f32,
    now: SharedString,
    /// How far its ground has the colour of the choice.
    ground: f32,
}

impl Marks {
    fn draw(&self) -> Div {
        let dot = (self.custom > 0.).then(|| {
            div()
                .absolute()
                .top(px(-2.))
                .right(px(-2.))
                .size(px(8.))
                .rounded_full()
                .border_1()
                .border_color(motion::mix(ui::BACK, ui::CHOSEN, self.ground))
                .bg(rgb(ui::ACCENT))
                .opacity(self.custom)
        });
        // On the foot of the picture, so nothing moves when the card turns to another state.
        let now = (self.current > 0.).then(|| {
            let mark = div()
                .px(px(4.))
                .rounded_full()
                .bg(rgb(ui::GREEN))
                .text_size(px(9.))
                .line_height(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(ui::SIDE))
                .whitespace_nowrap()
                .child(self.now.clone());
            let place = div().absolute().left(px(-10.)).right(px(-10.)).bottom(px(-4. - 3. * (1. - self.current)));
            place.flex().justify_center().opacity(self.current).child(mark)
        });
        div().absolute().top_0().left_0().size(px(SMALL)).children(dot).children(now)
    }
}

/// Tells which small picture is under the pointer.
fn hovering(id: SharedString, art: &str, cx: &mut Context<Busycrab>) -> gpui::Stateful<Div> {
    let (name, art) = (id.to_string(), art.to_owned());
    div()
        .id(SharedString::from(format!("{id}-over")))
        .on_hover(cx.listener(move |this, on, _, cx| this.hover_small(&name, &art, *on, cx)))
}

/// A small picture; it moves while it is chosen or under the pointer.
fn small(
    view: &Busycrab,
    id: &SharedString,
    art: &str,
    on: bool,
    chosen: bool,
    window: &mut Window,
    cx: &mut Context<Busycrab>,
) -> Div {
    let still = view.states.stills.get(art).cloned();
    let moves = on && (chosen || view.is_hovered(id)) && !motion::is_still();
    let t = motion::ease(key(id.clone(), "moves"), if moves { 1. } else { 0. }, motion::CALM, window, cx);
    let page = view.entrance(window, cx).1;
    let film = view.states.small(art).filter(|_| t > 0.).cloned();
    div()
        .relative()
        .flex_none()
        .size(px(SMALL))
        .children(still.map(|still| crate::film::small(still).grayscale(!on)))
        .children(film.map(|film| room(&view.screens[1], Thing::Small(film), t * page)))
}

/// The card in the chosen state and its settings.
fn stage(
    view: &Busycrab,
    panel: &Panel,
    state: &State,
    width: Pixels,
    window: &mut Window,
    cx: &mut Context<Busycrab>,
) -> impl IntoElement + use<> {
    let text = &panel.preview.text;
    let inner = width - px(32.);
    let alone = view.alone();
    let beside = width >= WIDE;
    let left = if beside { px(300.) } else { inner };
    let right = if beside { inner - left - px(24.) } else { inner };
    let scene = SharedString::from(format!("stage-{}", state.id));
    let t = motion::enter(key(scene.clone(), "stage"), motion::CALM, window, cx);
    let current = panel.preview.current.as_deref() == Some(&*state.id);

    let armed = view.armed(Reset::State).is_some();
    let warning = motion::ease(key("state-reset", "armed"), if armed { 1. } else { 0. }, motion::QUICK, window, cx);
    let reset = reset(view, Reset::State, &text.reset, state.custom, warning, window, cx);
    let head = div()
        .min_h(px(32.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .children(panel.preview.general.is_some().then(|| scope(alone, &panel.preview, window, cx)))
        .children(alone.then_some(reset));
    let name = div()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(9.))
        .opacity(0.25 + 0.75 * t)
        .child(ui::strong(&state.label).truncate())
        .when(current, |s| {
            s.child(div().flex_none().size(px(6.)).rounded_full().bg(rgb(ui::GREEN)))
                .child(ui::heading(&text.now).flex_none().ml(px(-3.)))
        });

    let off = !state.shown.checked;
    let dim = motion::ease(key("preview", "dim"), if off { 1. } else { 0. }, motion::CALM, window, cx);
    let fresh = motion::flash("opened", view.just_opened(cx), window, cx);
    let pull = view.pulled().map_or(0., f32::from);
    let pull = motion::land(key("line", "pull"), pull, view.pulled().is_none(), window, cx);
    let line = state.lines.get(view.states.line).or(state.lines.first()).map_or("", |l| l);
    let (details, own) = (view.typed(&state.text, cx), view.typed(&state.own_line, cx).filter(|t| !t.is_empty()));
    let card = Card {
        name: "preview",
        screens: &view.screens[1],
        film: &view.states.film,
        heading: &panel.discord.heading,
        title: view.card_title(panel, cx),
        details: details.as_deref().unwrap_or(&state.details),
        line: own.as_deref().unwrap_or(line),
        typed: own.is_some(),
        toward: view.states.toward,
        pull,
        fresh,
        hover: &state.hover,
        badge: &state.badge,
        badge_hover: &state.badge_hover,
        scene: format!("preview-{}", state.id).into(),
        way: WAY * view.states.way,
        note: &text.off,
        height: px(110.),
        flight: view.states.flight,
        picture: px(100.),
        enter: view.entrance(window, cx).1,
        dim,
        start: Some(view.since()),
    };
    let many = state.lines.len() > 1;
    let card = div()
        .id("card-lines")
        .debug_selector(|| "card-lines".into())
        .when(many, |s| s.cursor(if view.pulled().is_some() { CursorStyle::ClosedHand } else { CursorStyle::OpenHand }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _, cx| this.grab_line(event.position.x, cx)),
        )
        .on_scroll(rolls(false, cx))
        .child(card.draw(window, cx))
        .children(view.pulled().is_some().then(|| pulls(cx)));
    let shown = state.shown.id.clone();
    let shown = ui::switch_row(SharedString::from("state-shown"), &state.shown.label, state.shown.checked, window, cx)
        .on_click(cx.listener(move |this, _, _, cx| this.press(&shown, cx)));
    let tone = (!alone).then(|| tone(&panel.tone, window, cx));
    // In a narrow window the switches come first: they belong to the pages of the card.
    let (below, last) = if beside { (tone.map(|t| t.mt(px(8.))), None) } else { (None, tone) };
    let pages = lines(view, &panel.preview.text, state, window, cx);
    let states = alone.then(|| {
        let picker = picker(view, &panel.preview, left, window, cx);
        div().mt(px(8.)).flex().flex_col().gap(px(6.)).child(name).child(picker).child(shown)
    });
    let left = div().w(left).flex_none().flex().flex_col().child(card).child(pages).children(states).children(below);
    let come = motion::enter(key(("facet", view.states.facet as usize), "come"), motion::CALM, window, cx);
    // What stands above the switches is equally high, so they stay where they are.
    let above = div().h(px(34.)).flex().flex_col().justify_center();
    let place = div().w(right).flex_none().flex().flex_col().gap(px(8.));
    let right = if alone {
        place.child(above.child(facets(view, panel, window, cx))).child(
            match view.states.facet {
                Facet::Words => words(view, state, window, cx),
                Facet::Parts => parts(view, state, right, window, cx),
                Facet::Picture => looks(view, panel, state, right, window, cx),
            }
            .relative()
            .top(px(6. * (1. - come)))
            .opacity(0.25 + 0.75 * come)
            .when(beside, |s| s.min_h(px(384.))),
        )
    } else {
        place.child(above.child(ui::heading(&text.turns))).child(parts(view, state, right, window, cx))
    };
    div()
        .id("stage")
        .on_hover(cx.listener(|this, on, _, _| this.over_state(*on)))
        .p(px(16.))
        .rounded(px(14.))
        .bg(rgb(GROUND))
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(head)
        .child(
            div()
                .flex()
                .when(!beside, |s| s.flex_col())
                .gap(px(if beside { 24. } else { 16. }))
                .child(left)
                .child(right)
                .children(last),
        )
}

/// Follows the pointer wherever it goes while it holds the line.
fn pulls(cx: &mut Context<Busycrab>) -> impl IntoElement + use<> {
    let view = cx.entity();
    canvas(
        |_, _, _| {},
        move |_, (), window, _| {
            let moves = view.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase.capture() {
                    let held = event.pressed_button == Some(MouseButton::Left);
                    moves.update(
                        cx,
                        |this, cx| if held { this.pull_line(event.position.x, cx) } else { this.drop_line(cx) },
                    );
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase.capture() && event.button == MouseButton::Left {
                    view.update(cx, |this, cx| this.drop_line(cx));
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

fn rolls(upright: bool, cx: &mut Context<Busycrab>) -> impl Fn(&ScrollEvent, &mut Window, &mut App) + use<> {
    let view = cx.entity();
    move |event, _, cx| {
        let by = event.delta.pixel_delta(px(20.));
        if view.update(cx, |this, cx| this.roll_lines(by, upright, cx)) {
            cx.stop_propagation();
        }
    }
}

/// The texts the second line goes through: one mark for each, and the way to the next and the last.
fn lines(
    view: &Busycrab,
    text: &PreviewText,
    state: &State,
    window: &mut Window,
    cx: &mut Context<Busycrab>,
) -> impl IntoElement + use<> {
    let count = state.lines.len();
    let step = cx.listener(|this, at: &usize, _, cx| this.step(*at, cx));
    let choice = Choice::new("lines-of-state", count, Some(view.states.line), window, cx).follows(step);
    let dots = state.lines.iter().enumerate().map(|(i, line)| {
        let id = SharedString::from(format!("line-{i}"));
        let (dot, t, hover) = choice.item(i, id, line, Role::RadioButton, window, cx);
        // Many of them share the room of a few.
        let gap = if count > 8 { 8. } else { 12. };
        let tip = SharedString::from(line.clone());
        dot.h(px(26.))
            .w(px(8. + gap + 14. * t))
            .rounded(px(6.))
            .flex()
            .items_center()
            .justify_center()
            .child(div().w(px(8. + 14. * t)).h(px(8.)).rounded_full().bg(motion::mix(
                if hover > 0.5 { ui::SOFT } else { 0x6a6861 },
                ui::ACCENT,
                t,
            )))
            .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into())
            .on_click(cx.listener(move |this, _, _, cx| this.step(i, cx)))
    });
    let dots = dots.collect::<Vec<_>>();
    let mut arrow = |id: &'static str, label: &str, sign: &'static str, next: bool| {
        let (button, hover) = ui::press(id, Role::Button, window, cx);
        button
            .aria_label(label.to_owned())
            .flex_none()
            .size(px(28.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(ui::veil(ui::FILL_HOVER, 0xffffff2e, hover))
            .child(div().font_family(ui::SYMBOLS).text_size(px(17.)).line_height(px(17.)).pb(px(3.)).child(sign))
            .on_click(cx.listener(move |this, _, _, cx| this.turn_page(next, cx)))
    };
    let (back, next) = (arrow("line-back", &text.back, "‹", false), arrow("line-next", &text.next, "›", true));
    let row = div().id("lines-of-state").role(Role::RadioGroup).aria_label(text.turns.clone());
    let row = choice.keys(row.flex_1().flex().items_center().justify_center(), 1).children(dots);
    div()
        .id("line-pages")
        .debug_selector(|| "line-pages".into())
        .h(px(44.))
        .flex()
        .items_center()
        .justify_between()
        .on_scroll(rolls(true, cx))
        .when(count > 1, |s| s.child(back).child(row).child(next))
}

fn facets(view: &Busycrab, panel: &Panel, window: &mut Window, cx: &mut Context<Busycrab>) -> impl IntoElement + use<> {
    let text = &panel.preview.text;
    let all = [(Facet::Parts, &text.parts), (Facet::Words, &text.text), (Facet::Picture, &text.picture)];
    let chosen = all.iter().position(|(facet, _)| *facet == view.states.facet);
    let choice = Choice::new("facets", all.len(), chosen, window, cx);
    let items = all.iter().enumerate().map(|(i, (facet, label))| {
        let facet = *facet;
        ui::segment(&choice, i, SharedString::from(format!("facet-{i}")), label, window, cx)
            .flex_1()
            .min_h(px(30.))
            .justify_center()
            .text_center()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.states.facet = facet;
                cx.notify();
            }))
    });
    let items = items.collect::<Vec<_>>();
    choice.group(ui::segments("facets", &panel.preview.text.preview), 1, ui::CHOSEN, ui::CLEAR).children(items)
}

fn titled(title: &str) -> Div {
    div().flex().flex_col().gap(px(6.)).child(ui::heading(title))
}

fn words(view: &Busycrab, state: &State, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let come = motion::enter(key(SharedString::from(format!("words-{}", state.id)), "come"), motion::CALM, window, cx);
    let mut field = |field: &crate::model::Field| {
        let editor = view.find(&field.id)?;
        Some(titled(&field.label).child(input(editor, &field.label, 0., window, cx)))
    };
    let fields = [field(&state.text), field(&state.own_line)];
    let aim = if view.states.aim { &state.text } else { &state.own_line };
    // Only some texts know how many there are.
    let count = Some("{n}").filter(|n| view.states.aim && aim.hint.contains(n));
    let names = VARIABLES.into_iter().chain(count).map(|name| {
        let aim = aim.id.clone();
        ui::chip(SharedString::from(format!("state-{name}")), name, false, window, cx)
            .min_h(px(24.))
            .px(px(5.5))
            .py(px(1.))
            .text_size(px(11.5))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |this, _, window, cx| {
                if let Some(editor) = this.find(&aim) {
                    editor.insert(name, window, cx);
                }
            }))
    });
    let names = names.collect::<Vec<_>>();
    let names = ui::chips().gap(px(5.)).children(names);
    let fields = div()
        .relative()
        .left(px(WAY * view.states.way * (1. - come)))
        .opacity(0.25 + 0.75 * come)
        .flex()
        .flex_col()
        .gap(px(12.))
        .children(fields.into_iter().flatten());
    div().flex().flex_col().gap(px(12.)).child(fields).child(names)
}

/// The bar beside a row stands where the card is right now.
fn parts(view: &Busycrab, state: &State, width: Pixels, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    // The same control for every state, so a change of the state is seen in it.
    let name = |toggle: &Toggle| format!("part-{}", toggle.id.rsplit(':').next().unwrap_or_default()).into();
    let line = view.states.line;
    options(&state.parts, width, name, |t| t.checked && t.at == Some(line), window, cx)
}

fn looks(
    view: &Busycrab,
    panel: &Panel,
    state: &State,
    width: Pixels,
    window: &mut Window,
    cx: &mut Context<Busycrab>,
) -> Div {
    let preview = &panel.preview;
    let columns = (f32::from(width + px(6.)) / 40.).floor().clamp(5., 10.) as usize;
    let chosen = preview.pictures.iter().position(|p| p.id == state.picture);
    let choice = Choice::new("pictures", preview.pictures.len(), chosen, window, cx).even(columns);
    let pictures = preview.pictures.iter().enumerate().map(|(i, picture)| {
        let id = SharedString::from(format!("picture-{}", picture.id));
        let (item, _, hover) = choice.item(i, id.clone(), &picture.label, Role::RadioButton, window, cx);
        let value = picture.id.clone();
        let item = item
            .size(px(SMALL + 6.))
            .p(px(2.))
            .rounded(px(10.))
            .bg(ui::veil(ui::CLEAR, ui::FILL_HOVER, hover))
            .child(small(view, &id, &picture.art, true, false, window, cx))
            .on_click(cx.listener(move |this, _, _, cx| this.choose("art", &value, cx)));
        hovering(id, &picture.art, cx).flex_none().child(item)
    });
    let pictures = pictures.collect::<Vec<_>>();
    let group = div().id("pictures").role(Role::RadioGroup).aria_label(preview.text.picture.clone());
    let pictures = choice.group(group.mx(px(-3.)).flex().flex_wrap(), columns, ui::ACCENT, 0).children(pictures);
    let mut row = |what: &'static str, title: &str, list: &[Named], chosen: &str| {
        let at = list.iter().position(|n| n.id == chosen);
        let choice = Choice::new(what, list.len(), at, window, cx);
        let items = list.iter().enumerate().map(|(i, named)| {
            let value = named.id.clone();
            ui::segment(&choice, i, SharedString::from(format!("{what}-{value}")), &named.label, window, cx)
                .flex_1()
                .px(px(5.))
                .justify_center()
                .text_size(px(12.))
                .on_click(cx.listener(move |this, _, _, cx| this.choose(what, &value, cx)))
        });
        let items = items.collect::<Vec<_>>();
        titled(title).child(choice.group(ui::segments(what, title), 1, ui::CHOSEN, ui::CLEAR).children(items))
    };
    let background = row("background", &preview.text.background, &preview.backgrounds, &state.background);
    let costume = state.dressed.then(|| row("costume", &preview.text.costume, &preview.costumes, &state.costume));
    div().flex().flex_col().gap(px(10.)).child(pictures).child(background).children(costume)
}
