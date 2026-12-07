//! Interface translations.
//!
//! Strings live in `assets/locales/<lang>.ftl`, one catalog per language, in a
//! small subset of Project Fluent's syntax so the files can later go to a
//! translation service unchanged:
//!
//! ```text
//! # A comment
//! settings-nav-appearance = Appearance
//! composer-hint = Message { $target }
//! long-text = First line
//!     continues on the next line
//! ```
//!
//! Call [`tr`] for plain text and [`trf`] when the text has `{ $name }`
//! values. A key missing from the active language falls back to English, then
//! to the key itself, so a gap never hides a control. Tests keep the catalogs
//! in step with each other and with the keys the code uses.

use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU8, Ordering},
        OnceLock,
    },
};

/// The person's choice in Settings. `System` follows the Windows display language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    English,
    Danish,
    /// Unknown future values fall back to following Windows.
    #[default]
    #[serde(other)]
    System,
}

/// A language Relay has a catalog for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locale {
    English = 0,
    Danish = 1,
}

impl Locale {
    #[cfg_attr(not(test), allow(dead_code))]
    pub const ALL: [Locale; 2] = [Locale::English, Locale::Danish];

    /// BCP 47 tag, used for spellcheck defaults and the catalog file name.
    pub fn tag(self) -> &'static str {
        match self {
            Locale::English => "en",
            Locale::Danish => "da",
        }
    }

    /// The language's own name, shown in the picker whatever the active language is.
    pub fn native_name(self) -> &'static str {
        match self {
            Locale::English => "English",
            Locale::Danish => "Dansk",
        }
    }

    fn source(self) -> &'static str {
        match self {
            Locale::English => include_str!("../assets/locales/en.ftl"),
            Locale::Danish => include_str!("../assets/locales/da.ftl"),
        }
    }

    /// Picks a catalog for a language tag such as `da-DK` or `en-US`.
    #[cfg_attr(windows, allow(dead_code))]
    pub fn from_tag(tag: &str) -> Option<Locale> {
        let primary = tag
            .split(['-', '_', '.'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match primary.as_str() {
            "da" => Some(Locale::Danish),
            "en" => Some(Locale::English),
            _ => None,
        }
    }
}

impl Language {
    pub fn resolve(self) -> Locale {
        match self {
            Language::English => Locale::English,
            Language::Danish => Locale::Danish,
            Language::System => system_locale().unwrap_or(Locale::English),
        }
    }
}

static ACTIVE: AtomicU8 = AtomicU8::new(Locale::English as u8);

/// Switches the interface language. Takes effect from the next frame.
pub fn set_language(language: Language) {
    ACTIVE.store(language.resolve() as u8, Ordering::Relaxed);
}

pub fn active() -> Locale {
    match ACTIVE.load(Ordering::Relaxed) {
        1 => Locale::Danish,
        _ => Locale::English,
    }
}

type Catalog = HashMap<&'static str, String>;

fn catalogs() -> &'static [Catalog; 2] {
    static CATALOGS: OnceLock<[Catalog; 2]> = OnceLock::new();
    CATALOGS.get_or_init(|| {
        [
            parse(Locale::English.source()),
            parse(Locale::Danish.source()),
        ]
    })
}

/// The translated text for `key` in the active language.
pub fn tr(key: &str) -> &'static str {
    lookup(active(), key)
}

/// Like [`tr`], with `{ $name }` placeables filled in from `args`.
pub fn trf(key: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    fill(tr(key), args)
}

fn lookup(locale: Locale, key: &str) -> &'static str {
    let all = catalogs();
    if let Some(value) = all[locale as usize].get(key) {
        return value.as_str();
    }
    if let Some(value) = all[Locale::English as usize].get(key) {
        return value.as_str();
    }
    // Leaked once per missing key; tests keep this path unreachable in practice.
    static MISSING: OnceLock<std::sync::Mutex<HashMap<String, &'static str>>> = OnceLock::new();
    let mut missing = MISSING
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    missing
        .entry(key.to_owned())
        .or_insert_with(|| Box::leak(key.to_owned().into_boxed_str()))
}

fn fill(template: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let inner = after[..close].trim();
        match inner.strip_prefix('$') {
            Some(name) => match args.iter().find(|(arg, _)| *arg == name) {
                Some((_, value)) => out.push_str(&value.to_string()),
                None => out.push_str(&rest[open..open + close + 2]),
            },
            // Fluent string literal, e.g. { "{" } for a literal brace.
            None if inner.len() >= 2 && inner.starts_with('"') && inner.ends_with('"') => {
                out.push_str(&inner[1..inner.len() - 1])
            }
            None => out.push_str(&rest[open..open + close + 2]),
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

/// Parses the Fluent subset described in the module comment.
fn parse(source: &'static str) -> Catalog {
    let mut catalog = Catalog::new();
    let mut current: Option<(&'static str, String)> = None;
    for line in source.lines() {
        let continuation = line.starts_with(' ') || line.starts_with('\t');
        if continuation && !line.trim().is_empty() {
            if let Some((_, value)) = current.as_mut() {
                if !value.is_empty() {
                    value.push('\n');
                }
                value.push_str(line.trim());
                continue;
            }
        }
        if let Some((key, value)) = current.take() {
            catalog.insert(key, value);
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            if is_identifier(key) {
                current = Some((key, value.trim().to_owned()));
            }
        }
    }
    if let Some((key, value)) = current {
        catalog.insert(key, value);
    }
    catalog
}

fn is_identifier(key: &str) -> bool {
    key.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

#[cfg(windows)]
fn system_locale() -> Option<Locale> {
    // LANGID: the low ten bits are the primary language (LANG_DANISH = 0x06).
    let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    match id & 0x3ff {
        0x06 => Some(Locale::Danish),
        0x09 => Some(Locale::English),
        _ => None,
    }
}

#[cfg(not(windows))]
fn system_locale() -> Option<Locale> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .and_then(|value| Locale::from_tag(&value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn placeables(value: &str) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        let mut rest = value;
        while let Some(open) = rest.find("{ $").or_else(|| rest.find("{$")) {
            let after = &rest[open..];
            let close = after.find('}').expect("closed placeable");
            names.insert(after[1..close].trim().trim_start_matches('$').to_owned());
            rest = &after[close..];
        }
        names
    }

    #[test]
    fn every_language_has_every_english_key_with_the_same_values_to_fill() {
        let all = catalogs();
        let english = &all[Locale::English as usize];
        assert!(english.len() > 50, "the English catalog did not parse");
        for locale in Locale::ALL {
            let catalog = &all[locale as usize];
            let mut missing: Vec<_> = english.keys().filter(|k| !catalog.contains_key(*k)).collect();
            let mut extra: Vec<_> = catalog.keys().filter(|k| !english.contains_key(*k)).collect();
            missing.sort();
            extra.sort();
            assert!(missing.is_empty(), "{} lacks {missing:?}", locale.tag());
            assert!(extra.is_empty(), "{} has unknown keys {extra:?}", locale.tag());
            for (key, value) in catalog {
                assert!(!value.trim().is_empty(), "{}: {key} is empty", locale.tag());
                assert_eq!(
                    placeables(value),
                    placeables(&english[key]),
                    "{}: {key} fills different values than English",
                    locale.tag()
                );
            }
        }
    }

    /// Every `tr("…")`/`trf("…"` key in the client exists, and every catalog
    /// key is used, so translators never work on dead text.
    #[test]
    fn code_and_catalog_use_the_same_keys() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut used = BTreeSet::new();
        for entry in walk(&root) {
            let text = std::fs::read_to_string(&entry).unwrap();
            for call in ["tr(", "trf("] {
                let mut rest = text.as_str();
                while let Some(at) = rest.find(call) {
                    let before = rest[..at].chars().last();
                    let after = rest[at + call.len()..].trim_start();
                    rest = &rest[at + call.len()..];
                    if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    if let Some(key) = after.strip_prefix('"') {
                        let key = &key[..key.find('"').unwrap()];
                        // Skips this test's own text and the examples in comments.
                        if is_identifier(key) {
                            used.insert(key.to_owned());
                        }
                    }
                }
            }
        }
        let english = &catalogs()[Locale::English as usize];
        let unknown: Vec<_> = used.iter().filter(|k| !english.contains_key(k.as_str())).collect();
        assert!(unknown.is_empty(), "keys missing from en.ftl: {unknown:?}");
        let mut unused: Vec<_> = english
            .keys()
            .filter(|k| !used.contains(**k) && !k.starts_with("dyn-"))
            .collect();
        unused.sort();
        assert!(unused.is_empty(), "en.ftl keys no code uses: {unused:?}");
    }

    fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files.extend(walk(&path));
            } else if path.extension().is_some_and(|e| e == "rs") {
                files.push(path);
            }
        }
        files
    }

    #[test]
    fn parsing_filling_and_fallback() {
        let parsed = parse("# c\na = One\nb = Hi { $name }!\nc = First\n    second\n\nd = { \"{\" }x }\n");
        assert_eq!(parsed["a"], "One");
        assert_eq!(parsed["c"], "First\nsecond");
        assert_eq!(fill(&parsed["b"], &[("name", &"Mira")]), "Hi Mira!");
        assert_eq!(fill(&parsed["b"], &[]), "Hi { $name }!");
        assert_eq!(fill(&parsed["d"], &[]), "{x }");
        assert_eq!(lookup(Locale::Danish, "no-such-key"), "no-such-key");
        assert_eq!(Locale::from_tag("da-DK"), Some(Locale::Danish));
        assert_eq!(Locale::from_tag("en_GB.UTF-8"), Some(Locale::English));
        assert_eq!(Locale::from_tag("de-DE"), None);
        assert_eq!(Language::English.resolve(), Locale::English);
        assert_eq!(Language::Danish.resolve(), Locale::Danish);
        let saved: Language = serde_json::from_str("\"klingon\"").unwrap();
        assert_eq!(saved, Language::System);
    }

    #[test]
    fn danish_text_is_really_danish() {
        assert_eq!(lookup(Locale::Danish, "settings-nav-appearance"), "Udseende");
        assert_eq!(lookup(Locale::English, "settings-nav-appearance"), "Appearance");
    }
}
