// SPDX-License-Identifier: AGPL-3.0-or-later
// After match-sorter and remove-accents, which the source sorts its suggestions with

//! Finds what fits a query, the best first.

use base::Str;
use std::cmp::Ordering;

/// `matchSorter.rankings`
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

/// Letters with an accent, by what they become.
const LETTERS: &[(&str, &str)] = &[
    ("A", "ÀÁÂÃÄÅẤẮẲẴẶẦẰȂẢẠẨẪẬĀĂĄǍǺȀ"),
    ("AE", "ÆǼ"),
    ("C", "ÇḈĆĈĊČ"),
    ("D", "ÐĎĐḐ"),
    ("E", "ÈÉÊËẾḖỀḔḜȆẺẼẸỂỄỆĒĔĖĘĚȄȨ"),
    ("G", "ĜǴĞĠĢǦ"),
    ("H", "ĤĦḪȞḨ"),
    ("I", "ÌÍÎÏḮȊỈỊĨĪĬĮİǏȈ"),
    ("IJ", "Ĳ"),
    ("J", "Ĵ"),
    ("K", "ĶḰǨ"),
    ("L", "ĹĻĽĿ"),
    ("M", "Ḿ"),
    ("N", "ÑŃŅŇǸ"),
    ("O", "ÒÓÔÕÖØỐṌṒȎỎỌỔỖỘỜỞỠỚỢŌŎŐƠǑǾỒṐȌ"),
    ("OE", "Œ"),
    ("P", "Ṕ"),
    ("R", "ŔŖŘȒȐ"),
    ("S", "ŚŜŞȘŠṤṦ"),
    ("T", "ŢȚŤŦ"),
    ("TH", "Þ"),
    ("U", "ÙÚÛÜỦỤỬỮỰŨŪŬŮŰŲȖƯǓǕǗǙǛỨṸỪȔ"),
    ("W", "ŴẂẀ"),
    ("Y", "ÝŶŸỲ"),
    ("Z", "ŹŻŽ"),
    ("a", "àáâãäåấắẳẵặầằȃảạẩẫậāăąǎǻȁ"),
    ("ae", "æǽ"),
    ("c", "çḉćĉċč"),
    ("d", "ðďđḑ"),
    ("e", "èéêëếḗềḕḝȇẻẽẹểễệēĕėęěȅȩ"),
    ("f", "ƒ"),
    ("g", "ĝǵğġģǧ"),
    ("h", "ĥħḫȟḩ"),
    ("i", "ìíîïḯȋỉịĩīĭįıǐȉ"),
    ("ij", "ĳ"),
    ("j", "ĵǰ"),
    ("k", "ķḱǩ"),
    ("l", "ĺļľŀŁł"),
    ("m", "ḿ"),
    ("n", "ñńņňŉǹ"),
    ("o", "òóôõöøốṍṓȏỏọổỗộờởỡớợōŏőơǒǿồṑȍ"),
    ("oe", "œ"),
    ("p", "ṕ"),
    ("r", "ŕŗřȓȑ"),
    ("s", "śŝșşšſṥṧ"),
    ("t", "ţțťŧ"),
    ("th", "þ"),
    ("u", "ùúûüủụửữựũūŭůűųȗưǔǖǘǚǜứṹừȕ"),
    ("w", "ŵẃẁ"),
    ("y", "ýÿŷỳ"),
    ("z", "źżž"),
    ("Г", "Ѓ"),
    ("Е", "Ё"),
    ("И", "Й"),
    ("К", "Ќ"),
    ("г", "ѓ"),
    ("е", "ё"),
    ("и", "й"),
    ("к", "ќ"),
];
/// Letters whose accent is a sign of its own.
const PAIRS: &[(&str, &str)] = &[
    ("C\u{306}", "C"), ("c\u{306}", "c"), ("K\u{306}", "K"), ("k\u{306}", "k"), ("M\u{306}", "M"),
    ("m\u{306}", "m"), ("N\u{306}", "N"), ("n\u{306}", "n"), ("P\u{306}", "P"), ("p\u{306}", "p"),
    ("R\u{306}", "R"), ("r\u{306}", "r"), ("T\u{306}", "T"), ("t\u{306}", "t"), ("V\u{306}", "V"),
    ("v\u{306}", "v"), ("X\u{306}", "X"), ("x\u{306}", "x"), ("Y\u{306}", "Y"), ("y\u{306}", "y"),
    ("X\u{301}", "X"), ("x\u{301}", "x"), ("A\u{30b}", "A"), ("a\u{30b}", "a"), ("E\u{30b}", "E"),
    ("e\u{30b}", "e"), ("I\u{30b}", "I"), ("i\u{30b}", "i"), ("B\u{30c}", "B"), ("b\u{30c}", "b"),
    ("Č\u{323}", "C"), ("č\u{323}", "c"), ("Ê\u{30c}", "E"), ("ê\u{30c}", "e"), ("F\u{30c}", "F"),
    ("f\u{30c}", "f"), ("J\u{30c}", "J"), ("M\u{30c}", "M"), ("m\u{30c}", "m"), ("P\u{30c}", "P"),
    ("p\u{30c}", "p"), ("Q\u{30c}", "Q"), ("q\u{30c}", "q"), ("Ř\u{329}", "R"), ("ř\u{329}", "r"),
    ("V\u{30c}", "V"), ("v\u{30c}", "v"), ("W\u{30c}", "W"), ("w\u{30c}", "w"), ("X\u{30c}", "X"),
    ("x\u{30c}", "x"), ("Y\u{30c}", "Y"), ("y\u{30c}", "y"), ("A\u{327}", "A"), ("a\u{327}", "a"),
    ("B\u{327}", "B"), ("b\u{327}", "b"), ("Ɛ\u{327}", "E"), ("ɛ\u{327}", "e"), ("I\u{327}", "I"),
    ("i\u{327}", "i"), ("Ɨ\u{327}", "I"), ("ɨ\u{327}", "i"), ("M\u{327}", "M"), ("m\u{327}", "m"),
    ("O\u{327}", "O"), ("o\u{327}", "o"), ("Q\u{327}", "Q"), ("q\u{327}", "q"), ("U\u{327}", "U"),
    ("u\u{327}", "u"), ("X\u{327}", "X"), ("x\u{327}", "x"), ("Z\u{327}", "Z"), ("z\u{327}", "z"),
];

#[cfg(target_arch = "wasm32")]
fn normalize(value: &str) -> String {
    js_sys::JsString::from(value).normalize("NFC").into()
}
#[cfg(not(target_arch = "wasm32"))]
fn normalize(value: &str) -> String {
    value.to_owned()
}

fn without_accents(value: &str) -> String {
    if value.is_ascii() {
        return value.to_owned();
    }
    let value = normalize(value);
    let mut plain = String::with_capacity(value.len());
    let mut rest = value.as_str();
    while let Some(letter) = rest.chars().next() {
        if let Some((pair, plainly)) = PAIRS.iter().find(|(pair, _)| rest.starts_with(pair)) {
            plain.push_str(plainly);
            rest = &rest[pair.len()..];
            continue;
        }
        match LETTERS.iter().find(|(_, accented)| !letter.is_ascii() && accented.contains(letter)) {
            Some((plainly, _)) => plain.push_str(plainly),
            None => plain.push(letter),
        }
        rest = &rest[letter.len_utf8()..];
    }
    plain
}

struct Query {
    text: String,
    lower: Vec<u16>,
    len: usize,
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn acronym(text: &[u16]) -> Vec<u16> {
    let parts = |unit: u16| unit == u16::from(b' ') || unit == u16::from(b'-');
    let before = std::iter::once(u16::from(b' ')).chain(text.iter().copied());
    before.zip(text.iter().copied()).filter(|(before, unit)| parts(*before) && !parts(*unit)).map(|(_, unit)| unit).collect()
}

/// Between 1 and 2, by how far apart the letters stand.
fn closeness(text: &[u16], query: &[u16]) -> f64 {
    let mut at = 0;
    let mut first = None;
    for wanted in query {
        let Some(found) = text[at..].iter().position(|unit| unit == wanted) else { return rankings::NO_MATCH };
        at += found + 1;
        first = first.or(Some(at));
    }
    let spread = at - first.unwrap_or(at);
    // One letter answers before this, so the letters always stand apart.
    rankings::MATCHES + 1.0 / spread.max(1) as f64
}

fn rank(value: &str, query: &Query) -> f64 {
    let text = without_accents(value);
    if query.len > text.encode_utf16().count() {
        return rankings::NO_MATCH;
    }
    if text == query.text {
        return rankings::CASE_SENSITIVE_EQUAL;
    }
    let text = units(&text.to_lowercase());
    let wanted = &query.lower;
    if wanted.is_empty() {
        return rankings::STARTS_WITH;
    }
    let mut found = text.windows(wanted.len()).enumerate().filter(|(_, part)| part == wanted).map(|(at, _)| at).peekable();
    match found.peek().copied() {
        Some(0) if text.len() == wanted.len() => return rankings::EQUAL,
        Some(0) => return rankings::STARTS_WITH,
        Some(_) => {
            let starts_word = found.any(|at| text[at - 1] == u16::from(b' '));
            return if starts_word { rankings::WORD_STARTS_WITH } else { rankings::CONTAINS };
        }
        None if wanted.len() == 1 => return rankings::NO_MATCH,
        None => {}
    }
    if acronym(&text).windows(wanted.len()).any(|part| part == wanted) {
        return rankings::ACRONYM;
    }
    closeness(&text, wanted)
}

struct Ranked<'a, T> {
    item: &'a T,
    rank: f64,
    /// Which key, and which of its values.
    at: (usize, usize),
    value: Str,
}

/// `matchSorter(items, query, {keys, threshold})`. `keys` answers the values of each key in turn.
pub fn match_sorter<T: Clone>(
    items: &[T],
    query: &str,
    threshold: f64,
    keys: impl Fn(&T) -> Vec<Vec<Str>>,
) -> Vec<T> {
    let text = without_accents(query);
    let query = Query { lower: units(&text.to_lowercase()), len: text.encode_utf16().count(), text };
    let mut found: Vec<Ranked<'_, T>> = items
        .iter()
        .filter_map(|item| {
            let mut best = None::<Ranked<'_, T>>;
            for (key, values) in keys(item).into_iter().enumerate() {
                for (index, value) in values.into_iter().enumerate() {
                    let rank = rank(&value, &query);
                    if rank > best.as_ref().map_or(rankings::NO_MATCH, |best| best.rank) {
                        best = Some(Ranked { item, rank, at: (key, index), value });
                    }
                }
            }
            best.filter(|best| best.rank >= threshold)
        })
        .collect();
    found.sort_by(|a, b| {
        let by_rank = b.rank.partial_cmp(&a.rank).unwrap_or(Ordering::Equal);
        by_rank.then(a.at.cmp(&b.at)).then_with(|| locale_compare(&a.value, &b.value))
    });
    found.into_iter().map(|found| found.item.clone()).collect()
}

/// `a.localeCompare(b)`
pub fn locale_compare(a: &str, b: &str) -> Ordering {
    #[cfg(target_arch = "wasm32")]
    return base::time::compare(a, b, "", "{}");
    #[cfg(not(target_arch = "wasm32"))]
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| b.cmp(a))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(items: &[&'static str], query: &str) -> Vec<&'static str> {
        match_sorter(items, query, rankings::MATCHES, |item| vec![vec![Str::from(*item)]])
    }

    #[test]
    fn best_first() {
        let names = ["xgen", "game lounge", "general", "the general", "Gen", "gen", "good evening now", "none"];
        let expected = ["gen", "Gen", "general", "the general", "xgen", "good evening now", "game lounge"];
        assert_eq!(sorted(&names, "gen"), expected);
    }

    #[test]
    fn accents_and_single_letters() {
        assert_eq!(sorted(&["Ærø", "øl", "bar"], "ae"), ["Ærø"]);
        assert_eq!(sorted(&["Élan", "lane"], "elan"), ["Élan"]);
        assert_eq!(sorted(&["abc", "xyz"], "z"), ["xyz"]);
    }
}
