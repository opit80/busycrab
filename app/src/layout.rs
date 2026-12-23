//! Where every block stands: the rules of src/layout.ts for the moments before the service answers.
//! A place is the name of a page, `SIDE` or `HIDDEN`; the blocks of one place stand in the order of the list.
use crate::Page;
use crate::model::{Block, Layout, Tab};
use gpui::{Bounds, Pixels, Point};
use serde_json::json;

pub const SIDE: &str = "side";
pub const HIDDEN: &str = "hidden";

/// Id, place, and what it allows: `fixed`, `small`, `halves`.
const KINDS: [(&str, &str, bool, bool, bool); 19] = [
    ("status", SIDE, false, true, true),
    ("calendar", SIDE, false, true, false),
    ("numbers", SIDE, false, true, true),
    ("rank", SIDE, false, true, true),
    ("preview", "card", false, false, false),
    ("lines", "card", false, false, false),
    ("tone", "card", false, false, true),
    ("look", "card", false, false, true),
    ("title", "card", false, false, true),
    ("own", "card", false, false, true),
    ("scenes", "animations", true, false, false),
    ("daily", "stats", false, false, false),
    ("models", "stats", false, true, true),
    ("highlights", "stats", false, true, true),
    ("hours", "stats", false, true, true),
    ("week", "stats", false, true, true),
    ("general", "settings", true, false, false),
    ("language", "settings", true, false, false),
    ("doctor", "settings", true, false, false),
];

impl Block {
    pub fn allows(&self, place: &str) -> bool {
        self.place == place || !self.fixed && (place != SIDE || self.small)
    }
}

impl Layout {
    pub fn standard() -> Self {
        let tab =
            |page: Page| Tab { id: page.name().into(), shown: true, fixed: page == Page::Settings, ..Tab::default() };
        let block = |&(id, place, fixed, small, halves): &(&str, &str, bool, bool, bool)| Block {
            id: id.into(),
            place: place.into(),
            fixed,
            small,
            halves,
            ..Block::default()
        };
        Self { pages: Page::ALL.map(tab).into(), blocks: KINDS.iter().map(block).collect(), ..Self::default() }
    }

    /// An older service sends no arrangement, a broken file maybe a part of one.
    pub fn complete(mut self) -> Self {
        let standard = Self::standard();
        for tab in standard.pages {
            if self.tab(&tab.id).is_none() {
                self.pages.push(tab);
            }
        }
        for block in standard.blocks {
            if self.block(&block.id).is_none() {
                self.blocks.push(block);
            }
        }
        if !self.pages.iter().any(|t| t.shown) {
            self.pages.iter_mut().for_each(|t| t.shown = true);
        }
        self
    }

    pub fn tab(&self, id: &str) -> Option<&Tab> {
        self.pages.iter().find(|t| t.id == id)
    }

    pub fn block(&self, id: &str) -> Option<&Block> {
        self.blocks.iter().find(|b| b.id == id)
    }

    /// The visible pages in their order.
    pub fn shown(&self) -> impl Iterator<Item = Page> {
        self.pages.iter().filter(|t| t.shown).filter_map(|t| Page::parse(&t.id))
    }

    pub fn at(&self, place: &str) -> impl Iterator<Item = &Block> {
        self.blocks.iter().filter(move |b| b.place == place)
    }

    /// How many blocks of the same place stand before this one.
    pub fn index(&self, id: &str) -> usize {
        let Some(block) = self.block(id) else { return 0 };
        self.at(&block.place).position(|b| b.id == id).unwrap_or(0)
    }

    /// `index` counts the other blocks of the place.
    pub fn put(&mut self, id: &str, place: &str, index: usize) -> bool {
        let Some(from) = self.blocks.iter().position(|b| b.id == id && b.allows(place)) else { return false };
        let mut block = self.blocks.remove(from);
        block.place = place.into();
        let to = self.blocks.iter().enumerate().filter(|(_, b)| b.place == place).nth(index);
        let to = to.map_or(self.blocks.len(), |(i, _)| i);
        self.blocks.insert(to, block);
        true
    }

    pub fn turn(&mut self, id: &str) -> bool {
        let Some(block) = self.blocks.iter_mut().find(|b| b.id == id && b.halves) else { return false };
        block.half = !block.half;
        true
    }

    /// `index` counts the other visible pages; without one the page is hidden.
    pub fn put_tab(&mut self, id: &str, index: Option<usize>) -> bool {
        let Some(from) = self.pages.iter().position(|t| t.id == id && (index.is_some() || !t.fixed)) else {
            return false;
        };
        let mut tab = self.pages.remove(from);
        tab.shown = index.is_some();
        let to = index.and_then(|index| self.pages.iter().enumerate().filter(|(_, t)| t.shown).nth(index));
        let to = to.map_or(self.pages.len(), |(i, _)| i);
        self.pages.insert(to, tab);
        true
    }

    /// Would the user see any difference? The order between two places means nothing.
    pub fn same(&self, other: &Self) -> bool {
        let pages = |l: &Self| l.pages.iter().map(|t| (t.id.clone(), t.shown)).collect::<Vec<_>>();
        let blocks = |l: &Self| {
            let mut list = l.blocks.iter().map(|b| (b.place.clone(), b.id.clone(), b.half)).collect::<Vec<_>>();
            list.sort_by(|a, b| a.0.cmp(&b.0)); // keeps the order within a place
            list
        };
        pages(self) == pages(other) && blocks(self) == blocks(other)
    }

    /// Takes over how `other` is arranged and keeps its own words.
    pub fn follow(&mut self, other: &Self) {
        let last = usize::MAX;
        self.pages.sort_by_key(|t| other.pages.iter().position(|o| o.id == t.id).unwrap_or(last));
        self.blocks.sort_by_key(|b| other.blocks.iter().position(|o| o.id == b.id).unwrap_or(last));
        for tab in &mut self.pages {
            tab.shown = other.tab(&tab.id).map_or(tab.shown, |o| o.shown);
        }
        for block in &mut self.blocks {
            if let Some(other) = other.block(&block.id) {
                (block.place, block.half) = (other.place.clone(), other.half);
            }
        }
        self.custom = !self.same(&Self::standard());
    }

    pub fn command(&self) -> String {
        let pages = self.pages.iter().map(|t| json!({ "id": t.id, "shown": t.shown })).collect::<Vec<_>>();
        let blocks = self.blocks.iter().map(|b| json!({ "id": b.id, "place": b.place, "half": b.half }));
        format!("layout:{}", json!({ "pages": pages, "blocks": blocks.collect::<Vec<_>>() }))
    }
}

/// Two halves in a row share it; everything else has a row of its own.
pub fn rows<T>(items: impl IntoIterator<Item = T>, half: impl Fn(&T) -> bool) -> Vec<Vec<T>> {
    let mut rows: Vec<Vec<T>> = Vec::new();
    for item in items {
        match rows.last_mut() {
            Some(row) if row.len() == 1 && half(&row[0]) && half(&item) => row.push(item),
            _ => rows.push(vec![item]),
        }
    }
    rows
}

/// Where among `others` a block in the hand would go. `narrow`: narrower than this is a half, which is
/// passed sideways; a full one is passed at its middle, with the pointer or with the `middle` of the
/// block, whatever comes first. `now`: where it is among them already; from elsewhere the pointer decides.
pub fn index_at(
    others: &[Bounds<Pixels>],
    narrow: Pixels,
    pointer: Point<Pixels>,
    middle: Pixels,
    now: Option<usize>,
) -> usize {
    let passed = |(i, b): &(usize, &Bounds<Pixels>)| {
        if b.size.width < narrow && pointer.y >= b.top() && pointer.y < b.bottom() {
            return pointer.x > b.center().x;
        }
        let first = match now {
            Some(now) if *i < now => pointer.y.min(middle),
            Some(_) => pointer.y.max(middle),
            None => pointer.y,
        };
        first > b.center().y
    };
    others.iter().enumerate().rfind(passed).map_or(0, |(i, _)| i + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    fn ids(layout: &Layout, place: &str) -> Vec<String> {
        layout.at(place).map(|b| b.id.clone()).collect()
    }

    #[test]
    fn the_default_is_the_one_of_the_service() {
        let source = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../src/layout.ts")).unwrap();
        let table = source.split("const KINDS = {").nth(1).unwrap().split("\n}").next().unwrap();
        let theirs = table.lines().filter_map(|line| {
            let (id, rest) = line.trim().split_once(": { place: \"")?;
            let has = |word: &str| rest.contains(&format!("{word}: true"));
            let place = rest.split('"').next()?;
            Some((id.to_owned(), place.to_owned(), has("fixed"), has("small"), has("halves")))
        });
        let ours = KINDS.map(|(id, place, a, b, c)| (id.to_owned(), place.to_owned(), a, b, c));
        assert_eq!(theirs.collect::<Vec<_>>(), ours);
    }

    #[test]
    fn a_block_goes_only_where_it_may() {
        let mut l = Layout::standard();
        assert!(l.put("hours", SIDE, 1));
        assert_eq!(ids(&l, SIDE), ["status", "hours", "calendar", "numbers", "rank"]);
        assert!(l.put("hours", SIDE, 4) && l.put("status", "card", 99));
        assert_eq!(ids(&l, SIDE), ["calendar", "numbers", "rank", "hours"]);
        assert_eq!(ids(&l, "card").last().unwrap(), "status");
        let before = l.clone();
        assert!(!l.put("daily", SIDE, 0), "too wide for the column");
        assert!(!l.put("doctor", HIDDEN, 0) && !l.put("doctor", "card", 0), "it keeps its page");
        assert!(!l.put("nothing", "card", 0) && !l.turn("daily"));
        assert_eq!(l, before);
        assert!(l.put("doctor", "settings", 0));
        assert_eq!(ids(&l, "settings"), ["doctor", "general", "language"]);
    }

    #[test]
    fn pages_change_places_and_the_settings_stay() {
        let mut l = Layout::standard();
        assert!(l.put_tab("stats", Some(0)) && l.put_tab("card", None));
        assert_eq!(l.shown().collect::<Vec<_>>(), [Page::Stats, Page::Animations, Page::Settings]);
        assert!(l.put_tab("animations", None) && l.put_tab("stats", None) && !l.put_tab("settings", None));
        assert_eq!(l.shown().collect::<Vec<_>>(), [Page::Settings]);
        assert!(l.put_tab("card", Some(1)));
        assert_eq!(l.shown().collect::<Vec<_>>(), [Page::Settings, Page::Card]);
    }

    #[test]
    fn a_change_and_its_way_back_are_no_change() {
        let standard = Layout::standard();
        let mut l = standard.clone();
        l.put("calendar", "stats", 1);
        assert!(!l.same(&standard));
        l.put("calendar", SIDE, 1);
        assert!(l.same(&standard), "only the order between two places differs");
        l.turn("tone");
        assert!(!l.same(&standard));
    }

    #[test]
    fn older_and_broken_files_become_whole() {
        assert!(Layout::default().complete().same(&Layout::standard()));
        let part: Layout = serde_json::from_str(
            r#"{"pages":[{"id":"stats"},7],"blocks":[{"id":"new","place":"card","label":"?"},{"id":"rank","place":"hidden"}]}"#,
        )
        .unwrap();
        let l = part.complete();
        assert_eq!(l.shown().next(), Some(Page::Card));
        assert_eq!((l.blocks.len(), l.block("rank").unwrap().place.as_str()), (KINDS.len() + 1, HIDDEN));
        let none: Layout =
            serde_json::from_str(r#"{"pages":[{"id":"card"},{"id":"animations"},{"id":"stats"},{"id":"settings"}]}"#)
                .unwrap();
        assert_eq!(none.complete().shown().count(), 4, "never a window without pages");
    }

    #[test]
    fn the_answer_of_the_service_keeps_the_arrangement_and_brings_the_words() {
        let mut mine = Layout::standard();
        mine.put("hours", SIDE, 0);
        mine.put_tab("animations", None);
        let mut news = Layout::standard();
        news.blocks.iter_mut().for_each(|b| b.label = b.id.to_uppercase());
        news.follow(&mine);
        assert!(news.same(&mine) && news.custom);
        assert_eq!(news.at(SIDE).next().unwrap().label, "HOURS");
        news.follow(&Layout::standard());
        assert!(!news.custom);
    }

    #[test]
    fn the_command_holds_everything() {
        let mut l = Layout::standard();
        l.turn("tone");
        let command = l.command();
        let json: serde_json::Value = serde_json::from_str(command.strip_prefix("layout:").unwrap()).unwrap();
        assert_eq!((json["pages"].as_array().unwrap().len(), json["blocks"].as_array().unwrap().len()), (4, 19));
        assert_eq!(json["blocks"][6], json!({ "id": "tone", "place": "card", "half": true }));
    }

    #[test]
    fn halves_pair_up() {
        let pairs = |list: &[u8]| rows(list.iter().copied(), |x| *x == 0).iter().map(Vec::len).collect::<Vec<_>>();
        assert_eq!(pairs(&[0, 0, 0, 1, 0, 1, 0, 0]), [2, 1, 1, 1, 1, 2]);
        assert!(pairs(&[]).is_empty());
    }

    #[test]
    fn a_drop_goes_between_the_right_two() {
        let b = |x: f32, y: f32, w: f32, h: f32| Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
        // A full block, two halves of different height, a full block.
        let others = [b(0., 0., 600., 100.), b(0., 120., 290., 60.), b(310., 120., 290., 100.), b(0., 240., 600., 40.)];
        let at = |x: f32, y: f32| index_at(&others, px(400.), point(px(x), px(y)), px(y), None);
        assert_eq!((at(300., -50.), at(300., 40.), at(300., 60.)), (0, 0, 1));
        assert_eq!((at(100., 130.), at(200., 130.), at(400., 130.), at(500., 130.)), (1, 2, 2, 3));
        assert_eq!(at(100., 200.), 2, "below the short half, beside the tall one");
        assert_eq!((at(100., 230.), at(9., 270.), at(9., 999.)), (3, 4, 4));
        assert_eq!(index_at(&[], px(400.), point(px(0.), px(0.)), px(0.), None), 0);
        // Held at its top, a high block passes the next one with its middle, and stays there.
        let held =
            |y: f32, middle: f32, now| index_at(&others, px(400.), point(px(300.), px(y)), px(middle), Some(now));
        assert_eq!((held(10., 60., 0), held(10., 60., 1), held(10., 40., 0)), (1, 0, 0));
        assert_eq!((held(60., 90., 1), held(255., 265., 3)), (1, 4));
    }
}
