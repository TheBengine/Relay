//! Relay's own words in the new window, in the person's language.
//!
//! Panels, flows and answers are built in English in Rust and reach the page
//! as JSON text. Before they go out, [`deliver`] swaps every text the person
//! reads for its translation from `assets/locales/web/<lang>.po`, matched on
//! the whole English text. A text with no translation stays English, so a gap
//! never hides a control. Only fields meant to be read are touched (labels,
//! titles, texts, descriptions, placeholders, confirmations, error messages);
//! ids, values, addresses, code blocks and names of things are left alone.
//!
//! Benjamin chose on 12 Dec 2026 that the whole new window is English,
//! whatever the PC's language, so [`FOLLOW_LANGUAGE_SETTING`] is off and
//! everything goes out as written. Turned on, the language is Relay's own
//! setting (`language` in the preferences), which follows Windows unless the
//! person chose.

use super::super::{media, Core};
use crate::i18n::{Language, Locale};
use serde_json::Value;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The keys whose string values are read by the person (and any key ending
/// in `_help`).
const READ: &[&str] = &[
    "title", "text", "label", "description", "placeholder", "body", "error", "unit", "message", "note", "heading", "detail",
    "explanation", "headline", "why", "meta",
];

/// The keys whose values are lists of texts read by the person.
const READ_LISTS: &[&str] = &["notes"];

fn readable(key: &str) -> bool {
    READ.contains(&key) || key.ends_with("_help")
}

/// A language's words: whole texts, plus texts with holes (`{}` or `{name}`,
/// as in Rust's `format!`) for sentences built around a number or a name.
pub(super) struct Words {
    whole: HashMap<String, String>,
    /// Longest fixed text first, so the most specific pattern wins.
    patterns: Vec<Pattern>,
}

struct Pattern {
    /// The fixed pieces around the holes: one more than there are holes.
    pieces: Vec<String>,
    /// Each hole's name; empty for `{}`.
    names: Vec<String>,
    translation: String,
}

impl Words {
    fn new(whole: HashMap<String, String>) -> Self {
        let mut patterns: Vec<Pattern> = whole
            .iter()
            .filter_map(|(english, translation)| {
                let (pieces, names) = holes(english)?;
                Some(Pattern { pieces, names, translation: translation.clone() })
            })
            .collect();
        patterns.sort_by_key(|pattern| std::cmp::Reverse(pattern.pieces.iter().map(String::len).sum::<usize>()));
        Self { whole, patterns }
    }

    pub(super) fn get(&self, text: &str) -> Option<String> {
        if let Some(found) = self.whole.get(text) {
            return Some(found.clone());
        }
        // "2. Choose Join friends." in the help steps.
        if let Some((number, rest)) = text.split_once(". ") {
            if !number.is_empty() && number.len() <= 2 && number.bytes().all(|b| b.is_ascii_digit()) {
                if let Some(found) = self.whole.get(rest) {
                    return Some(format!("{number}. {found}"));
                }
            }
        }
        self.patterns.iter().find_map(|pattern| pattern.fill(text, self))
    }
}

/// Splits `format!`-style text into fixed pieces and hole names; `None`
/// without holes. `{{` and `}}` are not used in Relay's texts.
fn holes(text: &str) -> Option<(Vec<String>, Vec<String>)> {
    let (mut pieces, mut names, mut rest) = (Vec::new(), Vec::new(), text);
    while let Some(open) = rest.find('{') {
        let close = open + rest[open..].find('}')?;
        let name = &rest[open + 1..close];
        if !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '#' | '.' | '?')) {
            return None;
        }
        pieces.push(rest[..open].to_owned());
        names.push(name.split(':').next().unwrap_or_default().to_owned());
        rest = &rest[close + 1..];
    }
    if names.is_empty() {
        return None;
    }
    pieces.push(rest.to_owned());
    Some((pieces, names))
}

impl Pattern {
    /// The translation with this text's values in the holes, each value
    /// itself translated when it is a whole known text.
    fn fill(&self, text: &str, words: &Words) -> Option<String> {
        let mut rest = text.strip_prefix(self.pieces[0].as_str())?;
        let mut values = Vec::with_capacity(self.names.len());
        for (index, piece) in self.pieces.iter().enumerate().skip(1) {
            let end = if index == self.pieces.len() - 1 {
                if piece.is_empty() { rest.len() } else { rest.strip_suffix(piece.as_str())?.len() }
            } else if piece.is_empty() {
                return None; // two holes side by side cannot be told apart
            } else {
                rest.find(piece.as_str())?
            };
            let value = &rest[..end];
            if value.is_empty() {
                return None;
            }
            values.push(words.whole.get(value).cloned().unwrap_or_else(|| value.to_owned()));
            rest = &rest[end + piece.len()..];
        }
        if !rest.is_empty() {
            return None;
        }
        let (pieces, names) = holes(&self.translation)?;
        let mut unnamed = self.names.iter().enumerate().filter(|(_, name)| name.is_empty()).map(|(at, _)| at);
        let mut out = pieces[0].clone();
        for (name, piece) in names.iter().zip(&pieces[1..]) {
            let at = if name.is_empty() { unnamed.next()? } else { self.names.iter().position(|own| own == name)? };
            out.push_str(&values[at]);
            out.push_str(piece);
        }
        Some(out)
    }
}

fn catalog(locale: Locale) -> Option<&'static Words> {
    static DANISH: OnceLock<Words> = OnceLock::new();
    match locale {
        Locale::English => None,
        Locale::Danish => Some(DANISH.get_or_init(|| Words::new(parse(include_str!("../../assets/locales/web/da.po"))))),
    }
}

/// A small part of the gettext PO format: `msgid "…"` then `msgstr "…"`,
/// each optionally continued on following `"…"` lines, `#` comments, and the
/// escapes `\"`, `\\`, `\n` and `\t`. An empty msgstr means "not translated".
pub(super) fn parse(source: &str) -> HashMap<String, String> {
    #[derive(PartialEq)]
    enum Part {
        None,
        Id,
        Str,
    }
    let mut out = HashMap::new();
    let (mut id, mut text, mut part) = (String::new(), String::new(), Part::None);
    let mut finish = |id: &mut String, text: &mut String| {
        if !id.is_empty() && !text.is_empty() {
            out.insert(std::mem::take(id), std::mem::take(text));
        }
        id.clear();
        text.clear();
    };
    for line in source.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("msgid ") {
            finish(&mut id, &mut text);
            id = unquote(rest);
            part = Part::Id;
        } else if let Some(rest) = line.strip_prefix("msgstr ") {
            text = unquote(rest);
            part = Part::Str;
        } else if line.starts_with('"') {
            match part {
                Part::Id => id.push_str(&unquote(line)),
                Part::Str => text.push_str(&unquote(line)),
                Part::None => {}
            }
        }
    }
    finish(&mut id, &mut text);
    out
}

fn unquote(quoted: &str) -> String {
    let inner = quoted.trim().strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or_default();
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

thread_local! {
    /// The setting and the language it gave, so Windows is asked only once.
    static CHOSEN: Cell<Option<(Language, Locale)>> = const { Cell::new(None) };
}

/// Off: the new window is English everywhere (Benjamin, 12 Dec 2026).
const FOLLOW_LANGUAGE_SETTING: bool = false;

fn locale() -> Locale {
    if !FOLLOW_LANGUAGE_SETTING {
        return Locale::English;
    }
    let language = media::prefs_get::<Language>("language").unwrap_or_default();
    CHOSEN.with(|chosen| match chosen.get() {
        Some((was, locale)) if was == language => locale,
        _ => {
            let locale = language.resolve();
            chosen.set(Some((language, locale)));
            locale
        }
    })
}

/// Translates the readable texts of a message in place.
pub(super) fn translate(message: &mut Value, words: &Words) {
    match message {
        Value::Object(fields) => {
            // A code block shows text the person copies exactly.
            let code = fields.get("kind").and_then(Value::as_str) == Some("code");
            // A step of the voice delay budget ({"name": …, "ms": …}).
            let stage = fields.contains_key("ms") || fields.contains_key("min_ms");
            for (key, value) in fields.iter_mut() {
                match value {
                    Value::String(text) if (readable(key) && !(code && key == "text")) || (stage && key == "name") => {
                        match words.get(text) {
                            Some(translated) => *text = translated,
                            None => report_missing(text),
                        }
                    }
                    Value::Array(items) if READ_LISTS.contains(&key.as_str()) => {
                        for item in items.iter_mut() {
                            match item {
                                Value::String(text) => {
                                    if let Some(translated) = words.get(text) {
                                        *text = translated;
                                    }
                                }
                                other => translate(other, words),
                            }
                        }
                    }
                    _ => translate(value, words),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| translate(item, words)),
        _ => {}
    }
}

/// With `RELAY_I18N_MISSES` set (developers only), each readable text that
/// has no translation is written to the error output once, to find gaps.
fn report_missing(text: &str) {
    static ON: OnceLock<bool> = OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("RELAY_I18N_MISSES").is_some()) || !text.chars().any(char::is_alphabetic) {
        return;
    }
    static SEEN: std::sync::Mutex<Option<std::collections::HashSet<String>>> = std::sync::Mutex::new(None);
    if let Ok(mut seen) = SEEN.lock() {
        if seen.get_or_insert_with(Default::default).insert(text.to_owned()) {
            eprintln!("i18n miss: {text:?}");
        }
    }
}

/// `core.deliver` for this area, in the person's language.
pub(crate) fn deliver(core: &Core, message: &Value) {
    match catalog(locale()) {
        Some(words) => {
            let mut message = message.clone();
            translate(&mut message, words);
            core.deliver(&message);
        }
        None => core.deliver(message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_po_file_parses_with_continuations_and_escapes() {
        let words = parse("# c\nmsgid \"Save\"\nmsgstr \"Gem\"\n\nmsgid \"\"\n\"Two \"\n\"parts\"\nmsgstr \"To \\\"dele\\\"\\n\"\n\nmsgid \"Untranslated\"\nmsgstr \"\"\n");
        assert_eq!(words.get("Save").map(String::as_str), Some("Gem"));
        assert_eq!(words.get("Two parts").map(String::as_str), Some("To \"dele\"\n"));
        assert!(!words.contains_key("Untranslated"));
    }

    #[test]
    fn only_readable_texts_change_and_code_stays_exact() {
        let words = Words::new(parse("msgid \"Save\"\nmsgstr \"Gem\"\nmsgid \"Hosting\"\nmsgstr \"Hosting DA\"\n"));
        let mut message = json!({
            "kind": "event",
            "data": {
                "view": {"sections": [{"id": "Save", "title": "Hosting", "actions": [{"id": "save", "label": "Save"}],
                    "blocks": [{"kind": "code", "text": "Save"}, {"kind": "note", "text": "Save"}],
                    "fields": [{"id": "x", "label": "Save", "value": "Save", "options": [{"value": "Save", "label": "Save"}]}]}]}
            }
        });
        translate(&mut message, &words);
        let section = &message["data"]["view"]["sections"][0];
        assert_eq!(section["id"], "Save");
        assert_eq!(section["title"], "Hosting DA");
        assert_eq!(section["actions"][0]["label"], "Gem");
        assert_eq!(section["blocks"][0]["text"], "Save", "code is copied exactly");
        assert_eq!(section["blocks"][1]["text"], "Gem");
        assert_eq!(section["fields"][0]["value"], "Save");
        assert_eq!(section["fields"][0]["label"], "Gem");
        assert_eq!(section["fields"][0]["options"][0]["value"], "Save");
        assert_eq!(section["fields"][0]["options"][0]["label"], "Gem");
    }

    #[test]
    fn the_danish_catalog_loads_and_keeps_placeholders() {
        let words = catalog(Locale::Danish).unwrap();
        assert!(words.whole.len() > 1000);
        for (english, danish) in &words.whole {
            let mut own = holes(english).map(|(_, names)| names).unwrap_or_default();
            let mut theirs = holes(danish).map(|(_, names)| names).unwrap_or_default();
            own.sort();
            theirs.sort();
            assert_eq!(own, theirs, "{english} -> {danish}");
        }
    }

    #[test]
    fn texts_with_numbers_and_names_are_translated_around_them() {
        let words = Words::new(parse(concat!(
            "msgid \"Join {name}\"\nmsgstr \"Deltag i {name}\"\n",
            "msgid \"Ask {} to host at {}\"\nmsgstr \"Bed {} om at være vært på {}\"\n",
            "msgid \"Relay {version} is ready. It restarts {reason}.\"\nmsgstr \"Relay {version} er klar. Den genstarter {reason}.\"\n",
            "msgid \"after your call\"\nmsgstr \"efter dit opkald\"\n",
            "msgid \"Choose Join friends.\"\nmsgstr \"Vælg Deltag hos venner.\"\n",
        )));
        assert_eq!(words.get("Join Game night").as_deref(), Some("Deltag i Game night"));
        assert_eq!(words.get("Ask Bo to host at https://x").as_deref(), Some("Bed Bo om at være vært på https://x"));
        assert_eq!(
            words.get("Relay 1.2.0 is ready. It restarts after your call.").as_deref(),
            Some("Relay 1.2.0 er klar. Den genstarter efter dit opkald.")
        );
        assert_eq!(words.get("2. Choose Join friends.").as_deref(), Some("2. Vælg Deltag hos venner."));
        assert_eq!(words.get("Join "), None);
        assert_eq!(words.get("Something else"), None);
        let mut message = json!({"stages": [{"name": "Choose Join friends.", "ms": 3}], "notes": ["Join Bo"], "latency_help": "Join Al"});
        translate(&mut message, &words);
        assert_eq!(message["stages"][0]["name"], "Vælg Deltag hos venner.");
        assert_eq!(message["notes"][0], "Deltag i Bo");
        assert_eq!(message["latency_help"], "Deltag i Al");
    }
}
