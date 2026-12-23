// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/utils/SearchTextMatching.ts

use rustc_hash::FxHashMap;
use std::borrow::Cow;

/// Characters that look like others, and what they look like.
pub type Confusables = FxHashMap<char, String>;

/// SPDX-License-Identifier: Unicode-3.0, 1991-2023 Unicode, Inc. (`UnicodeConfusables.ts`): `code:codes,...`
const UNICODE_CONFUSABLES: &str = include_str!("confusables.txt");

#[derive(Clone, Debug, PartialEq)]
pub struct SearchTerm {
    lowered: String,
    /// The same with a hyphen for its first space, in what is typed as a whole.
    hyphenated: Option<String>,
    pub spans_whole_query: bool,
}

impl SearchTerm {
    pub fn new(lowered: impl Into<String>) -> Self {
        Self { lowered: lowered.into(), hyphenated: None, spans_whole_query: false }
    }
    fn is_met(&self, test: impl Fn(&str) -> bool) -> bool {
        test(&self.lowered) || self.hyphenated.as_deref().is_some_and(test)
    }
}

#[cfg(target_arch = "wasm32")]
fn normalize<'a>(text: &'a str, form: &str) -> Cow<'a, str> {
    if text.is_ascii() { Cow::Borrowed(text) } else { Cow::Owned(js_sys::JsString::from(text).normalize(form).into()) }
}
#[cfg(not(target_arch = "wasm32"))]
fn normalize<'a>(text: &'a str, _form: &str) -> Cow<'a, str> {
    Cow::Borrowed(text)
}

pub fn strip_combining_marks(text: &str) -> String {
    let without: String = normalize(text, "NFD").chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect();
    normalize(&without, "NFC").into_owned()
}

pub fn to_confusable_skeleton(text: &str, confusables: &Confusables) -> String {
    let mut skeleton = String::with_capacity(text.len());
    for character in normalize(text, "NFD").chars() {
        match confusables.get(&character) {
            Some(alike) => skeleton.push_str(alike),
            None => skeleton.push(character),
        }
    }
    normalize(&skeleton, "NFD").to_lowercase()
}

/// Do the letters of the needle stand in the haystack in that order?
pub fn fuzzy_search(needle: &str, haystack: &str) -> bool {
    let (wanted, there) = (needle.chars().count(), haystack.chars().count());
    if wanted >= there {
        return wanted == there && needle == haystack;
    }
    let mut rest = haystack.chars();
    needle.chars().all(|wanted| rest.any(|c| c == wanted))
}

/// 10: the same, 7: begins with it, 5: holds it, 3: holds all its words, 1: holds its letters in that order.
pub fn score_search_term(value: &str, term: &SearchTerm, fuzzy: bool) -> f64 {
    let lowered = value.to_lowercase();
    if term.is_met(|text| lowered.starts_with(text)) {
        return if lowered == term.lowered { 10.0 } else { 7.0 };
    }
    if term.is_met(|text| lowered.contains(text)) {
        return 5.0;
    }
    if term.lowered.split([',', ' ']).all(|word| lowered.contains(word)) {
        return 3.0;
    }
    if fuzzy && fuzzy_search(&term.lowered, value) { 1.0 } else { 0.0 }
}

/// Takes the term that fits best out of `terms`; the whole query takes them all.
pub fn consume_best_search_term(value: &str, terms: &mut Vec<SearchTerm>, fuzzy: bool) -> f64 {
    let mut best = (0.0, None);
    for (index, term) in terms.iter().enumerate() {
        let score = score_search_term(value, term, fuzzy);
        if score > best.0 {
            best = (score, Some(index));
        }
    }
    let (score, Some(index)) = best else { return 0.0 };
    if terms[index].spans_whole_query {
        terms.clear();
    } else {
        terms.remove(index);
    }
    score
}

/// Each word, and before them the whole query when it has a space.
pub fn build_channel_search_terms(query: &str) -> Vec<SearchTerm> {
    let whole = query.contains(' ').then(|| {
        let lowered = query.to_lowercase();
        SearchTerm { hyphenated: Some(lowered.replacen(' ', "-", 1)), lowered, spans_whole_query: true }
    });
    let words = query.split(' ').filter(|word| !word.is_empty()).map(|word| SearchTerm::new(word.to_lowercase()));
    whole.into_iter().chain(words).collect()
}

fn decode_code_points(encoded: &str) -> impl Iterator<Item = char> + '_ {
    encoded.split(' ').filter_map(|code| u32::from_str_radix(code, 16).ok().and_then(char::from_u32))
}

fn decode(encoded: &str) -> Confusables {
    let entry = |entry: &str| {
        let (from, to) = entry.split_once(':')?;
        Some((decode_code_points(from).next()?, decode_code_points(to).collect()))
    };
    encoded.split(',').filter_map(entry).collect()
}

/// The source loads the table when it is first needed; here it is read then.
pub fn unicode_confusables() -> &'static Confusables {
    thread_local!(static TABLE: &'static Confusables = Box::leak(Box::new(decode(UNICODE_CONFUSABLES))));
    TABLE.with(|table| *table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms_are_scored_by_how_well_they_fit() {
        let term = SearchTerm::new("gen");
        for (value, score) in [("gen", 10.0), ("general", 7.0), ("the general", 5.0), ("green", 1.0), ("neg", 0.0)] {
            assert_eq!(score_search_term(value, &term, true), score, "{value}");
        }
        assert_eq!(score_search_term("green", &term, false), 0.0);
        assert_eq!(score_search_term("chat general", &SearchTerm::new("general chat"), true), 3.0);
    }

    #[test]
    fn a_space_also_finds_a_hyphen() {
        let mut terms = build_channel_search_terms("Off Topic");
        assert_eq!(terms.len(), 3);
        assert_eq!(consume_best_search_term("off-topic", &mut terms, true), 7.0);
        assert!(terms.is_empty());
        let mut terms = build_channel_search_terms("topic commons");
        assert_eq!(consume_best_search_term("off-topic", &mut terms, true), 5.0);
        assert_eq!(terms.len(), 2);
    }

    #[test]
    fn characters_that_look_alike() {
        let table = unicode_confusables();
        assert!(table.len() > 5000);
        assert_eq!(to_confusable_skeleton("\u{430}lex", table), "alex");
    }
}
