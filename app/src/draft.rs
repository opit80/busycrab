//! What one text field has saved, sent and still has to send.

/// `MAX_TEXT` in src/config.ts, counted in UTF-16 units like there.
pub const MAX_TEXT: usize = 120;

pub fn fits(text: &str) -> bool {
    text.encode_utf16().count() <= MAX_TEXT
}

/// The longest start of `text` that has at most `max` UTF-16 units.
pub fn clip(text: &str, max: usize) -> &str {
    let mut units = 0;
    let end = text.char_indices().find(|(_, c)| {
        units += c.len_utf16();
        units > max
    });
    &text[..end.map_or(text.len(), |(i, _)| i)]
}

/// What the service makes of a text: single spaces, trimmed, limited.
fn clean(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    clip(&words, MAX_TEXT).trim_end().to_owned()
}

#[derive(Debug, Default)]
pub struct Draft {
    saved: String,
    /// Sent, but not in state.json yet.
    sent: Option<String>,
    /// How many of the texts sent have arrived in state.json.
    pub saves: usize,
}

impl Draft {
    pub fn new(saved: &str) -> Self {
        Self { saved: saved.to_owned(), ..Self::default() }
    }

    /// The value to send, or `None` if the text is not a change.
    pub fn commit(&mut self, text: &str) -> Option<String> {
        let value = clean(text);
        if value == *self.sent.as_ref().unwrap_or(&self.saved) {
            return None;
        }
        self.sent = Some(value.clone());
        Some(value)
    }

    /// Takes the value from state.json and returns the text the field should show now.
    /// `editing`: the field has the focus, so its text is the user's.
    pub fn refresh(&mut self, value: &str, text: &str, editing: bool) -> Option<String> {
        self.saved = value.to_owned();
        if self.sent.as_deref() == Some(value) {
            self.sent = None;
            self.saves += 1;
        }
        (!editing && self.sent.is_none() && text != value).then(|| value.to_owned())
    }

    /// The service has handled everything sent; from now on state.json decides.
    pub fn settle(&mut self) {
        self.sent = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_changes_are_sent_and_only_once() {
        let mut d = Draft::new("Kod");
        assert_eq!(d.commit("Kod"), None);
        assert_eq!(d.commit("  Kod  "), None);
        assert_eq!(d.commit("Çok  güzel\tkod 🦀 "), Some("Çok güzel kod 🦀".into()));
        assert_eq!(d.commit("Çok güzel kod 🦀"), None, "blur after Enter");
        assert_eq!(d.commit(""), Some(String::new()), "an empty text restores the built-in one");
    }

    #[test]
    fn a_refresh_never_replaces_text_being_edited() {
        let mut d = Draft::new("a");
        assert_eq!(d.refresh("b", "a, typing", true), None);
        assert_eq!(d.commit("a, typing"), Some("a, typing".into()));
    }

    #[test]
    fn a_sent_text_stays_until_the_service_answers() {
        let mut d = Draft::new("old");
        d.commit("new");
        assert_eq!(d.refresh("old", "new", false), None, "state.json is still the old one");
        assert_eq!(d.refresh("new", "new", false), None);
        assert_eq!(d.refresh("tray", "new", false), Some("tray".into()), "changed in the popup");
    }

    #[test]
    fn a_refused_text_settles_to_the_saved_one() {
        let mut d = Draft::new("");
        d.commit("Claude");
        assert_eq!(d.refresh("", "Claude", false), None);
        d.settle();
        assert_eq!(d.refresh("", "Claude", false), Some(String::new()));
    }

    #[test]
    fn long_texts_are_cut_between_characters() {
        assert_eq!(clip("ığüşöç", 3), "ığü");
        assert_eq!(clip("a🦀b", 2), "a");
        assert_eq!(clip("a🦀b", 3), "a🦀");
        let long = "🦀".repeat(80);
        assert!(!fits(&long));
        assert_eq!(Draft::default().commit(&long).unwrap().encode_utf16().count(), MAX_TEXT);
    }
}
