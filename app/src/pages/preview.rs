//! Every state of the card: a picker, the card in the chosen state, and what the user can change for
//! that state alone.
use crate::model::{Named, Panel, Preview, State};
use crate::motion::{self, key};
use crate::pages::animations::reset;
use crate::pages::card::{VARIABLES, input};
use crate::replica::{Card, Tip};
use crate::screen::{Thing, room};
use crate::states::{Facet, SMALL};
use crate::ui::{self, Choice};
use crate::view::{Busycrab, Reset};
use gpui::{Context, Div, FontWeight, MouseButton, Pixels, Role, SharedString, Window, div, prelude::*, px, rgb};
use std::rc::Rc;

/// The ground the chosen state stands on: all in it is for this state only.
const GROUND: u32 = 0x201f1e;
/// The card and its settings side by side, and the names in the picker.
const WIDE: Pixels = px(560.);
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
    let preview = &panel.preview;
    let title = ui::heading(&preview.text.preview).text_size(px(13.));
    let whole = div().flex().flex_col().gap(px(10.)).child(title);
    let whole = whole.child(picker(view, preview, width, window, cx));
    Some(whole.child(div().mt(px(4.)).child(stage(view, panel, state, width, window, cx))))
}

fn picker(
    view: &Busycrab,
    preview: &Preview,
    width: Pixels,
    window: &mut Window,
    cx: &mut Context<Busycrab>,
) -> impl IntoElement + use<> {
    let states = &preview.states;
    let named = width >= WIDE;
    // A name may have three lines, but no word is cut. East Asian ones break anywhere.
    let long = |word: &str| {
        let length = ui::length(word) * 0.86;
        if word.chars().any(|c| c > '\u{2e80}') { length / 3. + 12. } else { length }
    };
    let word = states.iter().flat_map(|s| s.label.split_whitespace()).map(long).fold(66., f32::max);
    let columns = if named { (f32::from(width) / (word + 52.)).clamp(3., 7.) as usize } else { 10 };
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
        let name = div()
            .min_w_0()
            .flex_1()
            .text_size(px(12.))
            .line_height(px(15.))
            .text_color(motion::mix(if on { ui::SOFT } else { ui::GREY }, ui::ON_CHOSEN, t))
            .child(div().pb(px(1.)).line_clamp(3).text_ellipsis().child(state.label.clone()));
        let item = item
            .rounded(px(10.))
            .p(px(4.))
            .when(!named, |s| s.p(px(2.)).size(px(SMALL + 6.)))
            .flex()
            .items_center()
            .gap(px(9.))
            .bg(ui::veil(ui::CLEAR, ui::FILL_HOVER, hover * (1. - t)))
            .child(div().relative().flex_none().child(picture).child(marks.draw()).children(above))
            .when(named, |s| s.min_h(px(44.)).child(name))
            .when(!named, |s| s.tooltip(move |_, cx| cx.new(|_| Tip(label.clone())).into()))
            .on_click(cx.listener(move |this, _, window, cx| this.pick(&pick, window, cx)));
        hovering(id, &state.art, cx).child(item)
    });
    let items = items.collect::<Vec<_>>();
    let group = div().id("states").role(Role::RadioGroup).aria_label(preview.text.preview.clone());
    choice
        .group(
            group.mx(px(-4.)).grid().grid_cols(columns as u16).gap(px(if named { 2. } else { 0. })),
            columns,
            ui::CHOSEN,
            0,
        )
        .children(items)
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
        .h(px(32.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(9.))
                .opacity(0.25 + 0.75 * t)
                .child(ui::strong(&state.label).text_size(px(15.)).truncate())
                .when(current, |s| {
                    s.child(div().flex_none().size(px(6.)).rounded_full().bg(rgb(ui::GREEN)))
                        .child(ui::heading(&text.now).flex_none().ml(px(-3.)))
                }),
        )
        .child(reset);

    let off = !state.shown.checked;
    let dim = motion::ease(key("preview", "dim"), if off { 1. } else { 0. }, motion::CALM, window, cx);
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
    let card = card.draw(window, cx);
    let shown = state.shown.id.clone();
    let shown = ui::switch_row(SharedString::from("state-shown"), &state.shown.label, state.shown.checked, window, cx)
        .on_click(cx.listener(move |this, _, _, cx| this.press(&shown, cx)));
    let left =
        div().w(left).flex_none().flex().flex_col().child(card).child(lines(view, state, window, cx)).child(shown);
    let come = motion::enter(key(("facet", view.states.facet as usize), "come"), motion::CALM, window, cx);
    let right = div().w(right).flex_none().flex().flex_col().gap(px(14.)).child(facets(view, panel, window, cx)).child(
        match view.states.facet {
            Facet::Words => words(view, state, window, cx),
            Facet::Parts => parts(state, window, cx),
            Facet::Picture => looks(view, panel, state, right, window, cx),
        }
        .relative()
        .top(px(6. * (1. - come)))
        .opacity(0.25 + 0.75 * come)
        .when(beside, |s| s.min_h(px(236.))),
    );
    div()
        .id("stage")
        .on_hover(cx.listener(|this, on, _, _| this.over_state(*on)))
        .p(px(16.))
        .pt(px(10.))
        .rounded(px(14.))
        .bg(rgb(GROUND))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(head)
        .child(
            div()
                .flex()
                .when(!beside, |s| s.flex_col())
                .gap(px(if beside { 24. } else { 10. }))
                .child(left)
                .child(right),
        )
}

/// One dot for each text the second line goes through.
fn lines(view: &Busycrab, state: &State, window: &mut Window, cx: &mut Context<Busycrab>) -> impl IntoElement + use<> {
    let count = state.lines.len();
    let step = cx.listener(|this, at: &usize, _, cx| this.step(*at, cx));
    let choice = Choice::new("lines-of-state", count, Some(view.states.line), window, cx).follows(step);
    let dots = state.lines.iter().enumerate().map(|(i, line)| {
        let id = SharedString::from(format!("line-{i}"));
        let (dot, t, hover) = choice.item(i, id, line, Role::RadioButton, window, cx);
        dot.h(px(20.))
            .w(px(12. + 10. * t))
            .rounded(px(6.))
            .flex()
            .items_center()
            .justify_center()
            .child(div().w(px(6. + 10. * t)).h(px(6.)).rounded_full().bg(motion::mix(
                if hover > 0.5 { ui::MUTED } else { 0x55534d },
                ui::ACCENT,
                t,
            )))
            .on_click(cx.listener(move |this, _, _, cx| this.step(i, cx)))
    });
    let dots = dots.collect::<Vec<_>>();
    let row = div().id("lines-of-state").role(Role::RadioGroup).h(px(28.)).flex().items_center().justify_center();
    choice.keys(row, 1).when(count > 1, |s| s.children(dots))
}

fn facets(view: &Busycrab, panel: &Panel, window: &mut Window, cx: &mut Context<Busycrab>) -> impl IntoElement + use<> {
    let text = &panel.preview.text;
    let all = [(Facet::Words, &text.text), (Facet::Parts, &text.parts), (Facet::Picture, &text.picture)];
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

fn parts(state: &State, window: &mut Window, cx: &mut Context<Busycrab>) -> Div {
    let tiles = state.parts.iter().map(|toggle| {
        let id = toggle.id.clone();
        // The same control for every state, so a change of the state is seen in it.
        let name = id.rsplit(':').next().unwrap_or_default().to_owned();
        ui::tile(SharedString::from(format!("part-{name}")), &toggle.label, toggle.checked, window, cx)
            .on_click(cx.listener(move |this, _, _, cx| this.press(&id, cx)))
    });
    let tiles = tiles.collect::<Vec<_>>();
    div().child(div().grid().grid_cols(2).gap(px(6.)).children(tiles))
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
