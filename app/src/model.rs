//! The JSON the service writes: `Panel` in src/menu.ts, `StatsView` in src/stats.ts and the
//! troubleshooter's checks. A missing or mistyped field falls back to its default, so a partial
//! or older file still shows everything it has.
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(d)?).unwrap_or_default())
}

/// Skips the broken items of a list instead of dropping the list.
fn list<'de, D: Deserializer<'de>, T: DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Array(items) => items.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect(),
        _ => Vec::new(),
    })
}

macro_rules! data {
    ($($(#[$meta:meta])* struct $name:ident { $($(#[$attr:meta])* $field:ident: $ty:ty = $with:literal,)* })*) => {$(
        $(#[$meta])*
        #[derive(Clone, Debug, Default, PartialEq, Deserialize)]
        #[serde(default)]
        pub struct $name { $($(#[$attr])* #[serde(deserialize_with = $with)] pub $field: $ty,)* }
    )*};
}

data! {
    struct Toggle {
        id: String = "lenient",
        label: String = "lenient",
        checked: bool = "lenient",
        /// What it puts on the card, or what it does.
        note: String = "lenient",
        /// Which of the lines of its state holds that, while it is on.
        at: Option<usize> = "lenient",
    }
    struct Group { title: String = "lenient", items: Vec<Toggle> = "list", }
    struct Languages { title: String = "lenient", card: Vec<Toggle> = "list", panel: Vec<Toggle> = "list", }
    struct Progress { done: f32 = "lenient", total: f32 = "lenient", label: String = "lenient", }
    /// The card with the words of Discord around it.
    struct Discord {
        heading: String = "lenient",
        name: String = "lenient",
        details: String = "lenient",
        state: String = "lenient",
        hover: String = "lenient",
        badge: String = "lenient",
        #[serde(rename = "badgeHover")]
        badge_hover: String = "lenient",
    }
    struct Field {
        id: String = "lenient",
        label: String = "lenient",
        value: String = "lenient",
        hint: String = "lenient",
        art: String = "lenient",
    }
    struct Fields { title: String = "lenient", fields: Vec<Field> = "list", }
    struct Editor { title: String = "lenient", reset: String = "lenient", groups: Vec<Fields> = "list", }
    struct Text {
        settings: String = "lenient",
        stats: String = "lenient",
        general: String = "lenient",
        card: String = "lenient",
        animations: String = "lenient",
        doctor: String = "lenient",
        check: String = "lenient",
        healthy: String = "lenient",
        variables: String = "lenient",
    }
    struct Tab { id: String = "lenient", label: String = "lenient", shown: bool = "lenient", fixed: bool = "lenient", }
    struct Block {
        id: String = "lenient",
        label: String = "lenient",
        place: String = "lenient",
        half: bool = "lenient",
        /// Keeps its page and cannot be hidden.
        fixed: bool = "lenient",
        /// Fits the left column.
        small: bool = "lenient",
        /// May take half the width.
        halves: bool = "lenient",
    }
    struct Words {
        edit: String = "lenient",
        done: String = "lenient",
        hidden: String = "lenient",
        restore: String = "lenient",
        hide: String = "lenient",
        show: String = "lenient",
        width: String = "lenient",
    }
    /// See layout.rs.
    struct Layout {
        custom: bool = "lenient",
        pages: Vec<Tab> = "list",
        blocks: Vec<Block> = "list",
        text: Words = "lenient",
    }
    struct Named { id: String = "lenient", label: String = "lenient", art: String = "lenient", }
    struct PreviewText {
        preview: String = "lenient",
        now: String = "lenient",
        text: String = "lenient",
        parts: String = "lenient",
        picture: String = "lenient",
        costume: String = "lenient",
        background: String = "lenient",
        reset: String = "lenient",
        off: String = "lenient",
        all: String = "lenient",
        one: String = "lenient",
        turns: String = "lenient",
        back: String = "lenient",
        next: String = "lenient",
    }
    /// One state of the card as Discord would show it, and what the user can change for it alone.
    struct State {
        id: String = "lenient",
        label: String = "lenient",
        custom: bool = "lenient",
        shown: Toggle = "lenient",
        art: String = "lenient",
        details: String = "lenient",
        lines: Vec<String> = "list",
        hover: String = "lenient",
        badge: String = "lenient",
        #[serde(rename = "badgeHover")]
        badge_hover: String = "lenient",
        text: Field = "lenient",
        #[serde(rename = "ownLine")]
        own_line: Field = "lenient",
        parts: Vec<Toggle> = "list",
        /// Ids from the lists of `Preview`.
        picture: String = "lenient",
        costume: String = "lenient",
        background: String = "lenient",
        /// Does the picture come in costumes?
        dressed: bool = "lenient",
    }
    struct Preview {
        /// The state on Discord right now.
        current: Option<String> = "lenient",
        /// How long each line stays; 0: only the first one is shown.
        #[serde(rename = "rotateSec")]
        rotate: u64 = "lenient",
        /// The card without the settings of single states; its parts are the general switches.
        general: Option<State> = "lenient",
        /// Empty with an older service.
        states: Vec<State> = "list",
        pictures: Vec<Named> = "list",
        costumes: Vec<Named> = "list",
        backgrounds: Vec<Named> = "list",
        text: PreviewText = "lenient",
    }
    struct Panel {
        visible: bool = "lenient",
        lang: String = "lenient",
        languages: Languages = "lenient",
        status: String = "lenient",
        note: String = "lenient",
        state: String = "lenient",
        title: String = "lenient",
        details: String = "lenient",
        line: String = "lenient",
        /// Epoch milliseconds; 0 while there is no card.
        start: i64 = "lenient",
        discord: Discord = "lenient",
        art: String = "lenient",
        progress: Option<Progress> = "lenient",
        show: Toggle = "lenient",
        snooze: Toggle = "lenient",
        /// The last 24 hours and the streak; empty before the first usage.
        stats: Vec<Tile> = "list",
        chips: Group = "lenient",
        look: Group = "lenient",
        tone: Group = "lenient",
        switches: Vec<Toggle> = "list",
        editor: Editor = "lenient",
        layout: Layout = "lenient",
        preview: Preview = "lenient",
        text: Text = "lenient",
    }

    struct Rank {
        level: u8 = "lenient",
        name: String = "lenient",
        text: String = "lenient",
        progress: f32 = "lenient",
    }
    struct Tile { label: String = "lenient", value: String = "lenient", note: String = "lenient", }
    struct Day { date: String = "lenient", text: String = "lenient", shade: usize = "lenient", }
    struct Part { tokens: f32 = "lenient", text: String = "lenient", }
    struct DailyDay {
        date: String = "lenient",
        short: String = "lenient",
        tokens: f32 = "lenient",
        text: String = "lenient",
        cost: String = "lenient",
        time: String = "lenient",
        lines: String = "lenient",
        /// In the order of `Daily::models`.
        split: Vec<Part> = "list",
    }
    struct Range {
        id: String = "lenient",
        label: String = "lenient",
        /// Days back from the last one.
        count: usize = "lenient",
        total: String = "lenient",
        cost: String = "lenient",
        average: String = "lenient",
        #[serde(rename = "averageTokens")]
        average_tokens: f32 = "lenient",
        change: String = "lenient",
        rising: bool = "lenient",
        active: String = "lenient",
        ticks: Vec<Part> = "list",
        /// In the order of `Daily::models`.
        split: Vec<Part> = "list",
    }
    struct DailyLabels {
        average: String = "lenient",
        change: String = "lenient",
        active: String = "lenient",
        cost: String = "lenient",
        time: String = "lenient",
        lines: String = "lenient",
        less: String = "lenient",
        more: String = "lenient",
    }
    struct Daily {
        title: String = "lenient",
        models: Vec<String> = "list",
        days: Vec<DailyDay> = "list",
        ranges: Vec<Range> = "list",
        labels: DailyLabels = "lenient",
    }
    struct Month { column: usize = "lenient", label: String = "lenient", }
    struct Days { title: String = "lenient", cells: Vec<Day> = "list", months: Vec<Month> = "list", }
    struct Hour { label: String = "lenient", text: String = "lenient", height: f32 = "lenient", }
    struct Hours { title: String = "lenient", busiest: usize = "lenient", bars: Vec<Hour> = "list", }
    struct Model { name: String = "lenient", text: String = "lenient", share: f32 = "lenient", }
    struct Models { title: String = "lenient", rows: Vec<Model> = "list", }
    struct Week { title: String = "lenient", columns: Vec<String> = "list", rows: Vec<Vec<String>> = "list", }
    struct Stats {
        rank: Option<Rank> = "lenient",
        tiles: Vec<Tile> = "list",
        daily: Daily = "lenient",
        days: Days = "lenient",
        hours: Hours = "lenient",
        models: Models = "lenient",
        week: Week = "lenient",
    }

    /// `ok: None` is a note, not a failure.
    struct Check { ok: Option<bool> = "lenient", name: String = "lenient", fix: String = "lenient", }
}

/// `None` while the file is half written or has no panel yet; the caller keeps the last good value.
pub fn parse_panel(json: &str) -> Option<Panel> {
    let mut state: Value = serde_json::from_str(json).ok()?;
    let panel = state.get_mut("panel").filter(|p| p.is_object())?.take();
    serde_json::from_value(panel).ok()
}

pub fn parse_stats(json: &str) -> Option<Stats> {
    serde_json::from_str(json).ok()
}

/// The troubleshooter prints one JSON array; anything else on its output is ignored.
pub fn parse_checks(output: &str) -> Option<Vec<Check>> {
    output.lines().rev().find_map(|line| serde_json::from_str(line.trim()).ok())
}

impl DailyDay {
    /// The models used that day, each with its share of the bar.
    pub fn parts(&self) -> impl Iterator<Item = (usize, f32)> {
        let sum: f32 = self.split.iter().map(|p| p.tokens.max(0.)).sum();
        self.split.iter().enumerate().filter(|(_, p)| p.tokens > 0.).map(move |(i, p)| (i, p.tokens / sum))
    }
}

impl Range {
    /// The highest value on the axis.
    pub fn top(&self) -> f32 {
        self.ticks.last().map_or(1., |t| t.tokens.max(1.))
    }
}

impl Panel {
    /// Every list where exactly one entry is chosen.
    fn choices(&mut self) -> [&mut Vec<Toggle>; 3] {
        [&mut self.tone.items, &mut self.languages.card, &mut self.languages.panel]
    }

    pub fn toggles(&mut self) -> impl Iterator<Item = &mut Toggle> {
        [&mut self.show, &mut self.snooze]
            .into_iter()
            .chain(&mut self.chips.items)
            .chain(&mut self.look.items)
            .chain(&mut self.switches)
            .chain(&mut self.tone.items)
            .chain(&mut self.languages.card)
            .chain(&mut self.languages.panel)
            .chain(self.preview.general.iter_mut().flat_map(|s| &mut s.parts))
            .chain(self.preview.states.iter_mut().flat_map(|s| std::iter::once(&mut s.shown).chain(&mut s.parts)))
    }

    /// Applies a click the way the service will.
    pub fn press(&mut self, id: &str) {
        if let Some(choice) = self.choices().into_iter().find(|c| c.iter().any(|t| t.id == id)) {
            for t in choice {
                t.checked = t.id == id;
            }
        } else {
            // A general switch is in more than one list.
            self.toggles().filter(|t| t.id == id).for_each(|t| t.checked = !t.checked);
        }
    }

    pub fn fields(&self) -> impl Iterator<Item = &Field> {
        self.editor.groups.iter().flat_map(|g| &g.fields)
    }

    pub fn state(&self, id: &str) -> Option<&State> {
        self.preview.states.iter().find(|s| s.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"panel":{"visible":true,"lang":"tr","state":"live","start":1797961089036,
        "progress":{"done":3,"total":5,"label":"3/5"},
        "tone":{"title":"Üslup","items":[{"id":"tone:plain","label":"Sade","checked":true},{"id":"tone:playful","label":"Esprili","checked":false}]},
        "switches":[{"id":"friends","label":"Arkadaş","checked":false}]}}"#;

    #[test]
    fn missing_fields_use_their_defaults() {
        let p = parse_panel(SAMPLE).unwrap();
        assert_eq!((p.lang.as_str(), p.start), ("tr", 1797961089036));
        assert_eq!(p.progress.unwrap().total, 5.0);
        assert!(p.chips.items.is_empty() && p.text.card.is_empty() && p.languages.card.is_empty());
        assert_eq!(parse_panel(r#"{"panel":{}}"#), Some(Panel::default()));
        assert_eq!(parse_panel(r#"{"panel":{"stats":null}}"#), Some(Panel::default()));
        assert_eq!(parse_stats("{}"), Some(Stats::default()));
    }

    #[test]
    fn mistyped_fields_do_not_hide_the_rest() {
        let p = parse_panel(
            r#"{"panel":{"title":7,"start":"x","progress":null,"details":"ok","text":[],
                "chips":{"title":"T","items":[{"id":"a","label":"A","checked":"yes"},3,null]}}}"#,
        )
        .unwrap();
        assert_eq!((p.title.as_str(), p.details.as_str(), p.start), ("", "ok", 0));
        assert_eq!(p.chips.items, [Toggle { id: "a".into(), label: "A".into(), checked: false, ..Toggle::default() }]);
    }

    #[test]
    fn half_written_files_are_refused() {
        assert_eq!(parse_panel(&SAMPLE[..SAMPLE.len() / 2]), None);
        assert_eq!(parse_panel(""), None);
        assert_eq!(parse_panel(r#"{"discord":true}"#), None);
        assert_eq!(parse_panel(r#"{"panel":null}"#), None);
        assert_eq!(parse_stats("{\"title\":"), None);
    }

    #[test]
    fn the_day_chart_survives_missing_parts() {
        let s = parse_stats(
            r#"{"daily":{"models":["a","b"],"days":[{"tokens":4,"split":[{"tokens":1},{"tokens":3}]},{"tokens":2},{"tokens":"x","split":[{}]}],
                "ranges":[{"id":"7","count":7,"averageTokens":2.5,"ticks":[{"tokens":0},{"tokens":5}]},{"id":"all"}]}}"#,
        )
        .unwrap();
        let parts = |i: usize| s.daily.days[i].parts().collect::<Vec<_>>();
        assert_eq!(parts(0), [(0, 0.25), (1, 0.75)]);
        assert!(parts(1).is_empty() && parts(2).is_empty());
        assert_eq!(s.daily.ranges.iter().map(Range::top).collect::<Vec<_>>(), [5., 1.]);
        assert_eq!(s.daily.ranges[0].average_tokens, 2.5);
    }

    #[test]
    fn a_press_selects_one_choice_or_flips_one_switch() {
        let mut p = parse_panel(SAMPLE).unwrap();
        p.press("tone:playful");
        assert_eq!(p.tone.items.iter().map(|t| t.checked).collect::<Vec<_>>(), [false, true]);
        p.press("friends");
        assert!(p.switches[0].checked);
        let before = p.clone();
        p.press("unknown");
        assert_eq!(p, before);
    }

    #[test]
    fn checks_keep_notes_apart_from_failures() {
        let c = parse_checks("(node) warning\n[{\"ok\":true,\"name\":\"a\"},{\"ok\":null,\"name\":\"b\",\"fix\":\"c\"},{\"ok\":false,\"name\":\"d\"}]\n").unwrap();
        assert_eq!(c.iter().map(|c| c.ok).collect::<Vec<_>>(), [Some(true), None, Some(false)]);
        assert_eq!(parse_checks("crashed"), None);
    }
}
