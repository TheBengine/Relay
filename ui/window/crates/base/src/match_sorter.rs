// SPDX-License-Identifier: AGPL-3.0-or-later
// From the npm package match-sorter 8.3.2 (MIT)

//! Finds what a search is about, the best first.

use crate::remove_accents::remove_accents;
use crate::Str;
use std::cmp::Ordering;

/// `matchSorter.rankings`: how well something matches. Between `MATCHES` and one more: how close together the letters are.
pub mod rankings {
    pub const CASE_SENSITIVE_EQUAL: f64 = 7.0;
    pub const EQUAL: f64 = 6.0;
    pub const STARTS_WITH: f64 = 5.0;
    pub const WORD_STARTS_WITH: f64 = 4.0;
    pub const CONTAINS: f64 = 3.0;
    pub const ACRONYM: f64 = 2.0;
    pub const MATCHES: f64 = 1.0;
    pub const NO_MATCH: f64 = 0.0;
}
use rankings::*;

const SPACE: u16 = b' ' as u16;
const HYPHEN: u16 = b'-' as u16;

#[cfg(target_arch = "wasm32")]
fn composed(text: &str) -> String {
    js_sys::JsString::from(text).normalize("NFC").into()
}
#[cfg(not(target_arch = "wasm32"))]
fn composed(text: &str) -> String {
    text.to_owned()
}
/// `a.localeCompare(b)`
#[cfg(target_arch = "wasm32")]
pub fn locale_compare(a: &str, b: &str) -> Ordering {
    let order = js_sys::JsString::from(a).locale_compare(b, &js_sys::Array::new(), &js_sys::Object::new());
    order.cmp(&0)
}
/// Near enough for tests: capitals after small letters.
#[cfg(not(target_arch = "wasm32"))]
pub fn locale_compare(a: &str, b: &str) -> Ordering {
    let plain = |text: &str| remove_accents(text).to_lowercase();
    plain(a).cmp(&plain(b)).then_with(|| b.cmp(a))
}

/// One text as JavaScript compares it, as it is and in small letters.
struct Prepared {
    text: Vec<u16>,
    lower: Vec<u16>,
}
impl Prepared {
    fn new(text: &str) -> Self {
        let text = if text.is_ascii() { text.to_owned() } else { remove_accents(&composed(text)) };
        Self { lower: text.to_lowercase().encode_utf16().collect(), text: text.encode_utf16().collect() }
    }
}

/// The first letter of each part, parted by spaces and hyphens.
fn acronym(text: &[u16]) -> Vec<u16> {
    let is_gap = |letter: u16| letter == SPACE || letter == HYPHEN;
    let mut before = SPACE;
    let mut letters = text.to_vec();
    letters.retain(|letter| is_gap(std::mem::replace(&mut before, *letter)) && !is_gap(*letter));
    letters
}

/// The letters stand in this order, with others between them.
fn closeness(text: &[u16], wanted: &[u16]) -> f64 {
    let mut at = 0;
    let mut first = None;
    for letter in wanted {
        let Some(found) = text.get(at..).and_then(|rest| rest.iter().position(|one| one == letter)) else { return NO_MATCH };
        at += found + 1;
        first.get_or_insert(at);
    }
    match first {
        Some(first) => MATCHES + 1.0 / (at - first) as f64,
        None => NO_MATCH,
    }
}

fn rank(text: &Prepared, wanted: &Prepared) -> f64 {
    if wanted.text.len() > text.text.len() {
        return NO_MATCH;
    }
    if wanted.text == text.text {
        return CASE_SENSITIVE_EQUAL;
    }
    let (text, wanted) = (&text.lower[..], &wanted.lower[..]);
    if text.starts_with(wanted) {
        return if text.len() == wanted.len() { EQUAL } else { STARTS_WITH };
    }
    let mut places = text.windows(wanted.len().max(1)).enumerate().filter(|(_, part)| *part == wanted).map(|(at, _)| at).peekable();
    if places.peek().is_some() {
        let after_space = places.any(|at| at > 0 && text.get(at - 1) == Some(&SPACE));
        return if after_space { WORD_STARTS_WITH } else { CONTAINS };
    }
    if wanted.len() == 1 {
        return NO_MATCH;
    }
    if acronym(text).windows(wanted.len()).any(|part| part == wanted) {
        return ACRONYM;
    }
    closeness(text, wanted)
}

struct Ranked<T> {
    item: T,
    text: Str,
    rank: f64,
    /// Which key, and which of its values.
    place: (usize, usize),
}

/// `matchSorter(items, value, {keys, threshold})`. `keys` answers the values of each key; one that is missing has none.
pub fn match_sorter<T>(
    items: impl IntoIterator<Item = T>,
    value: &str,
    threshold: f64,
    keys: impl Fn(&T) -> Vec<Vec<Str>>,
) -> Vec<T> {
    let wanted = Prepared::new(value);
    let mut found: Vec<Ranked<T>> = Vec::new();
    for item in items {
        let mut best = None;
        let mut best_rank = NO_MATCH;
        for (key, values) in keys(&item).into_iter().enumerate() {
            for (index, text) in values.into_iter().enumerate() {
                let rank = rank(&Prepared::new(&text), &wanted);
                if rank > best_rank {
                    best_rank = rank;
                    best = Some((text, (key, index)));
                }
            }
        }
        if let Some((text, place)) = best.filter(|_| best_rank >= threshold) {
            found.push(Ranked { item, text, rank: best_rank, place });
        }
    }
    found.sort_by(|a, b| {
        b.rank.total_cmp(&a.rank).then_with(|| a.place.cmp(&b.place)).then_with(|| locale_compare(&a.text, &b.text))
    });
    found.into_iter().map(|ranked| ranked.item).collect()
}

/// [`match_sorter`] without a threshold, over keys of one value each.
pub fn match_texts<T>(items: impl IntoIterator<Item = T>, value: &str, keys: impl Fn(&T) -> Vec<Str>) -> Vec<T> {
    match_sorter(items, value, MATCHES, |item| keys(item).into_iter().map(|text| vec![text]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_the_package_does() {
        const ALL: [&str; 14] = ["Apple", "apple pie", "Pineapple", "grape", "Big Apple", "A Pretty Place", "app", "APP", "éclair", "Eclair au chocolat", "blue-green", "banana", "ape", "zappy pal"];
        for (value, expected) in ANSWERS {
            let found = match_sorter(&ALL, value, MATCHES, |name| vec![vec![Str::Static(name), format!("id{}", name.encode_utf16().count()).into()]]);
            assert_eq!(found.into_iter().copied().collect::<Vec<_>>(), *expected, "{value}");
        }
    }
    const ANSWERS: &[(&str, &[&str])] = &[
        ("app", &["app", "APP", "Apple", "apple pie", "Big Apple", "Pineapple", "zappy pal", "A Pretty Place"]),
        ("APP", &["APP", "app", "Apple", "apple pie", "Big Apple", "Pineapple", "zappy pal", "A Pretty Place"]),
        ("ecl", &["éclair", "Eclair au chocolat"]),
        ("bg", &["blue-green", "Big Apple"]),
        ("apl", &["Apple", "apple pie", "Big Apple", "Pineapple", "zappy pal", "A Pretty Place"]),
        ("p", &["Pineapple", "A Pretty Place", "apple pie", "zappy pal", "ape", "app", "APP", "Apple", "Big Apple", "grape"]),
        ("id5", &["Apple", "grape"]),
        ("zz", &[]),
        ("é", &["éclair", "Eclair au chocolat", "A Pretty Place", "ape", "Apple", "apple pie", "Big Apple", "blue-green", "grape", "Pineapple"]),
        ("a p", &["A Pretty Place", "zappy pal", "apple pie"]),
        ("pple", &["Apple", "apple pie", "Big Apple", "Pineapple", "A Pretty Place"]),
    ];

    #[test]
    fn any_name_and_query() {
        let parts = ["general", "Ge", "gen-eral", "GE", "-", "_", "ﬁ", "é"];
        crate::random_text::survives(4_000, &parts, 5, |text, random| {
            let query = random.text(&["ge", "g", "ral", "é"], 2);
            match_texts([text.to_owned(), query.clone()], &query, |name| vec![name.clone().into()]);
        });
    }
}
