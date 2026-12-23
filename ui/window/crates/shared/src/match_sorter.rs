// SPDX-License-Identifier: AGPL-3.0-or-later
// After the npm package match-sorter, as far as the window uses it: text keys, no thresholds.

use base::Str;
use std::cmp::Ordering;

/// How well a text answers a query, best first. `Fuzzy` counts from 1 to 2.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub struct MatchRank(f64);

/// Without accents.
fn plain(text: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    if !text.is_ascii() {
        let apart = js_sys::JsString::from(text).normalize("NFD");
        return String::from(apart).chars().filter(|one| !('\u{300}'..='\u{36f}').contains(one)).collect();
    }
    text.to_owned()
}

fn acronym(text: &str) -> String {
    text.split([' ', '-']).filter_map(|word| word.chars().next()).collect()
}

fn fuzzy(text: &str, query: &str) -> Option<f64> {
    let text: Vec<char> = text.chars().collect();
    let (mut from, mut first, mut matched) = (0, None, 0u32);
    for wanted in query.chars() {
        let at = from + text.get(from..)?.iter().position(|one| *one == wanted)?;
        first.get_or_insert(at);
        matched += 1;
        from = at + 1;
    }
    let spread = (from - first?).max(1) as f64;
    Some(1.0 + f64::from(matched) / query.chars().count().max(1) as f64 * (1.0 / spread))
}

pub fn rank(text: &str, query: &str) -> Option<MatchRank> {
    let (text, query) = (plain(text), plain(query));
    if query.chars().count() > text.chars().count() {
        return None;
    }
    if text == query {
        return Some(MatchRank(7.0));
    }
    let (text, query) = (text.to_lowercase(), query.to_lowercase());
    let rank = if text == query {
        6.0
    } else if text.starts_with(&query) {
        5.0
    } else if text.contains(&format!(" {query}")) {
        4.0
    } else if text.contains(&query) {
        3.0
    } else if query.chars().count() == 1 {
        return None;
    } else if acronym(&text).contains(&query) {
        2.0
    } else {
        return fuzzy(&text, &query).map(MatchRank);
    };
    Some(MatchRank(rank))
}

/// By the alphabet of this PC.
pub fn compare(a: &str, b: &str) -> Ordering {
    #[cfg(target_arch = "wasm32")]
    return base::time::compare(a, b, &base::time::system_locale(), "{}");
    #[cfg(not(target_arch = "wasm32"))]
    a.cmp(b)
}

/// Keeps the items where a key answers the query: best first, then the earlier key, then by the alphabet.
pub fn match_sorter<T>(items: impl IntoIterator<Item = T>, query: &str, keys: impl Fn(&T) -> Vec<Str>) -> Vec<T> {
    let ranked = items.into_iter().filter_map(|item| {
        let mut best: Option<(MatchRank, usize, Str)> = None;
        for (index, key) in keys(&item).into_iter().enumerate() {
            if let Some(rank) = rank(&key, query).filter(|rank| best.as_ref().is_none_or(|best| *rank > best.0)) {
                best = Some((rank, index, key));
            }
        }
        best.map(|best| (best, item))
    });
    let mut ranked: Vec<_> = ranked.collect();
    ranked.sort_by(|((a, a_key, a_text), _), ((b, b_key, b_text), _)| {
        let by_rank = b.partial_cmp(a).unwrap_or(Ordering::Equal);
        by_rank.then(a_key.cmp(b_key)).then_with(|| compare(a_text, b_text))
    });
    ranked.into_iter().map(|(_, item)| item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn better_answers_stand_first() {
        let names = ["My general", "general", "agenera", "garden", "voice"];
        let found = match_sorter(names, "gen", |name| vec![Str::Static(name)]);
        assert_eq!(found, ["general", "My general", "agenera", "garden"]);
    }
}

#[cfg(test)]
mod random_texts {
    use super::{match_sorter, rank};
    use base::random_text::survives;

    #[test]
    fn any_name_and_query() {
        survives(4_000, &["general", "Ge", "gen-eral", "GE", "-", "_", "ﬁ", "é"], 5, |text, random| {
            let query = random.text(&["ge", "g", "ral", "é"], 2);
            rank(text, &query);
            match_sorter([text.to_owned(), query.clone()], &query, |name| vec![view::Str::from(name.clone())]);
        });
    }
}
