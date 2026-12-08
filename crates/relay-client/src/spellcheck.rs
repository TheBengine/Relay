//! Spellcheck for the message box, using the dictionaries Windows already has.
//!
//! Windows' spellchecking API (`ISpellCheckerFactory`) offers a checker per
//! installed language. Relay checks with every chosen language and marks a
//! word only when all of them reject it, so Danish and English can be mixed in
//! one message. By default the chosen languages are Relay's interface
//! language, the Windows regional format and English, as far as Windows has
//! dictionaries for them.
//!
//! Text is checked on the UI thread only when it changes. Mentions, emoji
//! codes, links, code and the word still being typed are never marked.

use eframe::egui::{self, text::LayoutJob, Color32, Stroke};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, ops::Range};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    /// Language tags such as `da-DK`. Empty means automatic.
    pub languages: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            languages: Vec::new(),
        }
    }
}

/// A misspelt word under the pointer, kept while its menu is open.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub range: Range<usize>,
    pub word: String,
    pub suggestions: Vec<String>,
}

#[derive(Default)]
pub struct Spellcheck {
    engine: Option<platform::Engine>,
    engine_languages: Vec<String>,
    checked: String,
    errors: Vec<Range<usize>>,
    ignored: HashSet<String>,
    pub menu: Option<Menu>,
}

impl Spellcheck {
    /// Misspelt byte ranges of `text`; cached until the text or languages change.
    pub fn errors(&mut self, settings: &Settings, text: &str) -> &[Range<usize>] {
        if !settings.enabled || text.trim().is_empty() {
            self.errors.clear();
            self.checked.clear();
            return &self.errors;
        }
        let wanted = self.wanted_languages(settings);
        if self.engine.is_none() || self.engine_languages != wanted {
            self.engine = platform::Engine::new(&wanted);
            self.engine_languages = wanted;
            self.checked.clear();
            self.checked.push('\u{0}');
        }
        if self.checked != text {
            self.checked = text.to_owned();
            let found = self
                .engine
                .as_ref()
                .map(|engine| engine.check(text))
                .unwrap_or_default();
            self.errors = found
                .into_iter()
                .filter(|range| worth_marking(text, range.clone()))
                .filter(|range| !self.ignored.contains(&text[range.clone()].to_lowercase()))
                .collect();
        }
        &self.errors
    }

    /// The misspelt range that contains byte `at`, if any.
    pub fn error_at(&self, at: usize) -> Option<Range<usize>> {
        self.errors
            .iter()
            .find(|range| range.start <= at && at <= range.end)
            .cloned()
    }

    pub fn suggestions(&self, word: &str) -> Vec<String> {
        let mut found = self
            .engine
            .as_ref()
            .map(|engine| engine.suggest(word))
            .unwrap_or_default();
        found.dedup();
        found.truncate(5);
        found
    }

    /// Adds the word to the Windows dictionary, for every app.
    pub fn add_to_dictionary(&mut self, word: &str) {
        if let Some(engine) = &self.engine {
            engine.add(word);
        }
        self.forget_result();
    }

    /// Stops marking the word until Relay closes.
    pub fn ignore(&mut self, word: &str) {
        self.ignored.insert(word.to_lowercase());
        self.forget_result();
    }

    fn forget_result(&mut self) {
        self.checked.clear();
        self.checked.push('\u{0}');
    }

    /// Languages Windows has a spellchecker for, as language tags. Read once
    /// per run: a dictionary installed later is found after a restart.
    pub fn available_languages(&self) -> Vec<String> {
        available().to_vec()
    }

    /// The languages in use: the chosen ones, or the automatic choice.
    pub fn wanted_languages(&self, settings: &Settings) -> Vec<String> {
        let available = available();
        if !settings.languages.is_empty() {
            return settings
                .languages
                .iter()
                .filter(|tag| available.iter().any(|a| a.eq_ignore_ascii_case(tag)))
                .cloned()
                .collect();
        }
        static REGIONAL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        let regional = REGIONAL.get_or_init(platform::regional_format);
        automatic_languages(available, &[crate::i18n::active().tag(), regional, "en-US"])
    }
}

fn available() -> &'static [String] {
    static AVAILABLE: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    AVAILABLE.get_or_init(platform::supported_languages)
}

/// One dictionary per preferred language, in order: the exact tag if Windows
/// has it, else the first dictionary for the same language.
pub fn automatic_languages(available: &[String], preferred: &[&str]) -> Vec<String> {
    let mut chosen: Vec<String> = Vec::new();
    for want in preferred {
        let primary = primary(want);
        if primary.is_empty() || chosen.iter().any(|tag| self::primary(tag) == primary) {
            continue;
        }
        let pick = available
            .iter()
            .find(|tag| tag.eq_ignore_ascii_case(want))
            .or_else(|| available.iter().find(|tag| self::primary(tag) == primary));
        if let Some(tag) = pick {
            chosen.push(tag.clone());
        }
    }
    chosen
}

fn primary(tag: &str) -> String {
    tag.split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// False for words that are not prose: mentions, channels, emoji codes,
/// links, code, words with digits, and the word still being typed.
pub fn worth_marking(text: &str, range: Range<usize>) -> bool {
    if range.start >= range.end || range.end > text.len() || !text.is_char_boundary(range.start)
        || !text.is_char_boundary(range.end)
    {
        return false;
    }
    let word = &text[range.clone()];
    if word.chars().any(|c| c.is_ascii_digit()) {
        return false;
    }
    // Still being typed: nothing after it yet.
    if range.end == text.len() {
        return false;
    }
    // The whitespace-separated token around the word.
    let token_start = text[..range.start]
        .rfind(char::is_whitespace)
        .map(|at| at + text[at..].chars().next().unwrap().len_utf8())
        .unwrap_or(0);
    let token_end = text[range.end..]
        .find(char::is_whitespace)
        .map(|at| range.end + at)
        .unwrap_or(text.len());
    let token = &text[token_start..token_end];
    if token.starts_with(['@', '#', ':', '<'])
        || token.contains("://")
        || token.starts_with("www.")
        || token.contains('@')
    {
        return false;
    }
    // Inside a code span or block: an odd number of backticks before it.
    if text[..range.start].matches('`').count() % 2 == 1 {
        return false;
    }
    true
}

/// Underlines `errors` (byte ranges of `job.text`) in `color`.
pub fn underline(job: &mut LayoutJob, errors: &[Range<usize>], color: Color32) {
    if errors.is_empty() {
        return;
    }
    let stroke = Stroke::new(1.5_f32, color);
    let mut sections = Vec::with_capacity(job.sections.len() + errors.len() * 2);
    for section in job.sections.drain(..) {
        let mut cuts = vec![section.byte_range.start, section.byte_range.end];
        for error in errors {
            for at in [error.start, error.end] {
                if section.byte_range.start < at && at < section.byte_range.end {
                    cuts.push(at);
                }
            }
        }
        cuts.sort_unstable();
        cuts.dedup();
        for (index, pair) in cuts.windows(2).enumerate() {
            let mut piece = section.clone();
            piece.byte_range = pair[0]..pair[1];
            if index > 0 {
                piece.leading_space = 0.0;
            }
            if errors
                .iter()
                .any(|error| error.start <= pair[0] && pair[1] <= error.end)
            {
                piece.format.underline = stroke;
            }
            sections.push(piece);
        }
    }
    job.sections = sections;
}

/// Byte offset of character `index` in `text`.
pub fn char_to_byte(text: &str, index: usize) -> usize {
    text.char_indices()
        .nth(index)
        .map(|(at, _)| at)
        .unwrap_or(text.len())
}

/// Shows the suggestions menu for a word picked with a right-click. Returns
/// the replacement text when the person picked one.
pub fn menu_ui(ui: &mut egui::Ui, spell: &mut Spellcheck) -> Option<(Range<usize>, String)> {
    use crate::i18n::{tr, trf};
    let menu = spell.menu.clone()?;
    let mut chosen = None;
    if menu.suggestions.is_empty() {
        ui.label(egui::RichText::new(tr("spell-no-suggestions")).weak());
    }
    for suggestion in &menu.suggestions {
        if ui.button(egui::RichText::new(suggestion).strong()).clicked() {
            chosen = Some((menu.range.clone(), suggestion.clone()));
            ui.close_menu();
        }
    }
    ui.separator();
    if ui
        .button(trf("spell-add-word", &[("word", &menu.word)]))
        .clicked()
    {
        spell.add_to_dictionary(&menu.word);
        spell.menu = None;
        ui.close_menu();
    }
    if ui.button(tr("spell-ignore-word")).clicked() {
        spell.ignore(&menu.word);
        spell.menu = None;
        ui.close_menu();
    }
    if chosen.is_some() {
        spell.menu = None;
    }
    chosen
}

#[cfg(windows)]
mod platform {
    use std::ops::Range;
    use windows::{
        core::{HSTRING, PWSTR},
        Win32::{
            Globalization::{
                GetUserDefaultLocaleName, IEnumSpellingError, ISpellChecker,
                ISpellCheckerFactory, ISpellingError, SpellCheckerFactory,
            },
            System::Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, IEnumString,
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
            },
        },
    };

    pub struct Engine {
        checkers: Vec<ISpellChecker>,
    }

    /// The next error, or None at the end (S_FALSE) or on failure.
    fn next_error(errors: &IEnumSpellingError) -> Option<ISpellingError> {
        let mut item = None;
        let result = unsafe { errors.Next(&mut item) };
        if result.is_ok() {
            item
        } else {
            None
        }
    }

    fn factory() -> Option<ISpellCheckerFactory> {
        unsafe {
            // Usually already initialised by the window; a different mode is fine.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER).ok()
        }
    }

    fn strings(list: IEnumString) -> Vec<String> {
        let mut out = Vec::new();
        loop {
            let mut item = [PWSTR::null()];
            let mut fetched = 0u32;
            let result = unsafe { list.Next(&mut item, Some(&mut fetched as *mut u32)) };
            if result.is_err() || fetched == 0 || item[0].is_null() {
                break;
            }
            unsafe {
                if let Ok(text) = item[0].to_string() {
                    out.push(text);
                }
                CoTaskMemFree(Some(item[0].0 as *const _));
            }
        }
        out
    }

    pub fn supported_languages() -> Vec<String> {
        let Some(factory) = factory() else {
            return Vec::new();
        };
        unsafe { factory.SupportedLanguages() }
            .map(strings)
            .unwrap_or_default()
    }

    pub fn regional_format() -> String {
        let mut buffer = [0u16; 85];
        let length = unsafe { GetUserDefaultLocaleName(&mut buffer) };
        if length <= 1 {
            return String::new();
        }
        String::from_utf16_lossy(&buffer[..length as usize - 1])
    }

    impl Engine {
        pub fn new(languages: &[String]) -> Option<Self> {
            let factory = factory()?;
            let checkers: Vec<_> = languages
                .iter()
                .filter_map(|tag| unsafe { factory.CreateSpellChecker(&HSTRING::from(tag.as_str())) }.ok())
                .collect();
            (!checkers.is_empty()).then_some(Self { checkers })
        }

        /// Byte ranges every checker rejects.
        pub fn check(&self, text: &str) -> Vec<Range<usize>> {
            let wide = HSTRING::from(text);
            // UTF-16 offset to byte offset.
            let mut offsets = Vec::with_capacity(wide.len() + 1);
            for (at, ch) in text.char_indices() {
                for _ in 0..ch.len_utf16() {
                    offsets.push(at);
                }
            }
            offsets.push(text.len());
            let mut agreed: Option<Vec<Range<usize>>> = None;
            for checker in &self.checkers {
                let mut found = Vec::new();
                let Ok(errors) = (unsafe { checker.ComprehensiveCheck(&wide) }) else {
                    return Vec::new();
                };
                while let Some(error) = next_error(&errors) {
                    let (Ok(start), Ok(length)) = (unsafe { error.StartIndex() }, unsafe { error.Length() }) else {
                        break;
                    };
                    let (start, end) = (start as usize, start as usize + length as usize);
                    if end < offsets.len() {
                        found.push(offsets[start]..offsets[end]);
                    }
                }
                agreed = Some(match agreed {
                    None => found,
                    Some(previous) => previous.into_iter().filter(|r| found.contains(r)).collect(),
                });
            }
            agreed.unwrap_or_default()
        }

        pub fn suggest(&self, word: &str) -> Vec<String> {
            let wide = HSTRING::from(word);
            let mut out = Vec::new();
            for checker in &self.checkers {
                // Only languages that reject the word have useful suggestions.
                let rejects = unsafe { checker.Check(&wide) }
                    .ok()
                    .is_some_and(|errors| next_error(&errors).is_some());
                if rejects {
                    if let Ok(list) = unsafe { checker.Suggest(&wide) } {
                        out.extend(strings(list));
                    }
                }
            }
            out
        }

        pub fn add(&self, word: &str) {
            let wide = HSTRING::from(word);
            // The first language is the person's main one.
            if let Some(checker) = self.checkers.first() {
                let _ = unsafe { checker.Add(&wide) };
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use std::ops::Range;

    pub struct Engine;

    pub fn supported_languages() -> Vec<String> {
        Vec::new()
    }

    pub fn regional_format() -> String {
        String::new()
    }

    impl Engine {
        pub fn new(_: &[String]) -> Option<Self> {
            None
        }
        pub fn check(&self, _: &str) -> Vec<Range<usize>> {
            Vec::new()
        }
        pub fn suggest(&self, _: &str) -> Vec<String> {
            Vec::new()
        }
        pub fn add(&self, _: &str) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{text::TextFormat, FontId};

    fn range_of(text: &str, word: &str) -> Range<usize> {
        let at = text.find(word).unwrap();
        at..at + word.len()
    }

    #[test]
    fn only_prose_words_are_marked() {
        let text = "helo @Mira :smiel: #genral https://exmple.com `codde` mira@exmple.dk 3rd typin";
        assert!(worth_marking(text, range_of(text, "helo")));
        for skip in ["Mira", "smiel", "genral", "exmple.com", "codde", "3rd", "mira"] {
            assert!(!worth_marking(text, range_of(text, skip)), "{skip}");
        }
        // The last word is still being typed.
        assert!(!worth_marking(text, range_of(text, "typin")));
        assert!(worth_marking("æbel og", 0.."æbel".len()));
        assert!(!worth_marking("æbel", 0..1), "not a character boundary");
    }

    #[test]
    fn underline_splits_sections_without_changing_text() {
        let text = "hello wrold and mor";
        let mut job = LayoutJob::default();
        let format = TextFormat {
            font_id: FontId::proportional(14.0),
            ..Default::default()
        };
        job.append(&text[..9], 0.0, format.clone());
        job.append(&text[9..], 0.0, format);
        let errors = [range_of(text, "wrold")];
        underline(&mut job, &errors, Color32::RED);
        assert_eq!(job.text, text);
        let marked: Vec<_> = job
            .sections
            .iter()
            .filter(|s| s.format.underline.width > 0.0)
            .map(|s| &text[s.byte_range.clone()])
            .collect();
        assert_eq!(marked, ["wro", "ld"]);
        let covered: usize = job.sections.iter().map(|s| s.byte_range.len()).sum();
        assert_eq!(covered, text.len());
    }

    #[test]
    fn automatic_languages_prefer_exact_tags_and_one_per_language() {
        let available: Vec<String> = ["en-GB", "en-US", "da-DK", "de-DE"].map(String::from).into();
        assert_eq!(automatic_languages(&available, &["da", "da-DK", "en-US"]), ["da-DK", "en-US"]);
        assert_eq!(automatic_languages(&available, &["en", "", "en-US"]), ["en-GB"]);
        assert!(automatic_languages(&available, &["fr-FR"]).is_empty());
    }

    #[test]
    fn character_positions_become_byte_offsets() {
        assert_eq!(char_to_byte("æøå x", 3), "æøå".len());
        assert_eq!(char_to_byte("ab", 9), 2);
    }
}
