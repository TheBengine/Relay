// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/utils/SearchQueryParser.ts: how a query falls into filters and text

use super::search_dates::{is_duration, is_search_date_value};
use editor::core::wide::{is_space, Wide};
use editor::search::search_token_node::{SearchChip, SearchChipRole};

/// One `key:value` of a query. Offsets count UTF-16 units.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedToken {
    pub key: String,
    pub value: String,
    pub start: i32,
    pub value_start: i32,
    pub end: i32,
    pub raw: String,
    pub exclude: bool,
}

#[derive(Default)]
pub struct Tokenized {
    pub tokens: Vec<ParsedToken>,
    pub content: String,
    pub exact_phrases: Vec<String>,
    pub chips: Vec<SearchChip>,
}

const SPACE: u16 = b' ' as u16;
const COLON: u16 = b':' as u16;
const MINUS: u16 = b'-' as u16;
const BACKSLASH: u16 = b'\\' as u16;

pub fn is_quote_char(one: char) -> bool {
    matches!(one, '"' | '\u{201c}' | '\u{201d}' | '\u{201f}' | '\u{2033}' | '\u{ab}' | '\u{bb}')
}

fn is_quote(unit: u16) -> bool {
    char::from_u32(unit.into()).is_some_and(is_quote_char)
}

const KNOWN_KEYS: [&str; 30] = [
    "from", "-from", "mentions", "-mentions", "in", "-in", "before", "during", "on", "after", "has", "-has", "pinned",
    "author-type", "sort", "order", "mature", "embed-type", "-embed-type", "embed-provider", "-embed-provider", "link",
    "-link", "filename", "-filename", "ext", "-ext", "last", "beforeid", "afterid",
];

fn is_known_key(key: &str) -> bool {
    KNOWN_KEYS.contains(&key) || matches!(key, "any" | "scope")
}

pub const HAS_FILTERS: [&str; 9] = ["image", "sound", "video", "file", "sticker", "embed", "link", "poll", "snapshot"];
pub const AUTHOR_FILTERS: [&str; 3] = ["user", "bot", "webhook"];
pub const EMBED_TYPE_FILTERS: [&str; 4] = ["image", "video", "sound", "article"];
pub const SORT_FIELDS: [&str; 2] = ["timestamp", "relevance"];
pub const SORT_ORDERS: [&str; 2] = ["asc", "desc"];

pub fn one_of(all: &[&'static str], value: &str) -> Option<&'static str> {
    all.iter().copied().find(|one| *one == value)
}

pub fn normalize_has_value(value: &str) -> Option<&'static str> {
    match value.to_lowercase().as_str() {
        "forward" => Some("snapshot"),
        lowered => one_of(&HAS_FILTERS, lowered),
    }
}

pub fn normalize_token(value: &str) -> String {
    value.trim().to_lowercase()
}

/// `{key, exclude, valueStart}`
fn match_filter_key_at(query: &[u16], index: usize) -> Option<(String, bool, usize)> {
    let exclude = query[index] == MINUS;
    let key_start = index + usize::from(exclude);
    let length = query.get(key_start..)?.iter().position(|unit| *unit == COLON || *unit == SPACE)?;
    let cursor = key_start + length;
    if query[cursor] != COLON || length == 0 {
        return None;
    }
    let key = String::from_utf16_lossy(&query[key_start..cursor]).to_lowercase();
    is_known_key(&key).then_some((key, exclude, cursor + 1))
}

fn end_of_value(query: &[u16], from: usize) -> usize {
    let (mut in_quotes, mut escaped) = (false, false);
    for (at, unit) in query.iter().copied().enumerate().skip(from) {
        if escaped {
            escaped = false;
        } else if unit == BACKSLASH {
            escaped = true;
        } else if is_quote(unit) {
            in_quotes = !in_quotes;
        } else if !in_quotes && unit == SPACE {
            return at;
        }
    }
    query.len()
}

/// The words outside quotes, and what stands in quotes.
fn words_and_phrases(text: &str) -> (String, Vec<String>) {
    let (mut content, mut phrases) = (String::new(), Vec::new());
    let mut chars = text.chars();
    while let Some(one) = chars.next() {
        if !is_quote_char(one) {
            content.push(one);
            continue;
        }
        let mut phrase = String::new();
        while let Some(one) = chars.next() {
            if one == '\\' {
                phrase.extend(chars.next());
            } else if is_quote_char(one) {
                break;
            } else {
                phrase.push(one);
            }
        }
        let phrase = phrase.trim();
        if !phrase.is_empty() {
            phrases.push(phrase.to_owned());
        }
    }
    (content.split_whitespace().collect::<Vec<_>>().join(" "), phrases)
}

pub fn tokenize(query: &Wide) -> Tokenized {
    let units = query.units();
    let mut found = Tokenized::default();
    let mut remaining: Vec<u16> = Vec::new();
    let (mut i, mut position) = (0, 0);
    while i < units.len() {
        let matched = if units[i] == SPACE { None } else { match_filter_key_at(units, i) };
        let Some((key, exclude, value_start)) = matched else {
            i += 1;
            continue;
        };
        let j = units[value_start..].iter().position(|unit| *unit != SPACE).map_or(units.len(), |more| value_start + more);
        let chip = |role, start: usize, end: usize, mutable| SearchChip {
            role,
            exclude,
            start: start as i32,
            end: end as i32,
            mutable,
        };
        found.chips.push(chip(SearchChipRole::Key, i, value_start, false));
        remaining.extend(&units[position..i]);
        let without_value = j >= units.len() || (j > value_start && match_filter_key_at(units, j).is_some());
        let end = if without_value { value_start } else { end_of_value(units, j) };
        if !without_value {
            let value = String::from_utf16_lossy(&units[j..end]);
            if is_value_chippable(&key, &value) {
                found.chips.push(chip(SearchChipRole::Value, value_start, end, is_value_mutable(&key)));
            } else if !value.trim().is_empty() {
                found.chips.push(chip(SearchChipRole::UnappliedValue, value_start, end, true));
            }
            let raw = String::from_utf16_lossy(&units[i..end]);
            let (start, value_start, end) = (i as i32, j as i32, end as i32);
            found.tokens.push(ParsedToken { key, value, start, value_start, end, raw, exclude });
        }
        position = end;
        i = end;
    }
    remaining.extend(&units[position..]);
    (found.content, found.exact_phrases) = words_and_phrases(&String::from_utf16_lossy(&remaining));
    found
}

pub fn split_csv(input: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut chars = input.chars().peekable();
    loop {
        while chars.next_if(|one| one.is_whitespace() || *one == ',').is_some() {}
        if chars.peek().is_none() {
            break;
        }
        let quoted = chars.next_if(|one| is_quote_char(*one)).is_some();
        let (mut item, mut ended) = (String::new(), false);
        while let Some(one) = chars.next() {
            match one {
                '\\' => item.extend(chars.next()),
                ',' if !quoted => {
                    ended = true;
                    break;
                }
                _ if quoted && is_quote_char(one) => break,
                _ => item.push(one),
            }
        }
        if !ended {
            chars.by_ref().find(|one| *one == ',');
        }
        let item = item.trim();
        if !item.is_empty() {
            items.push(item.to_owned());
        }
    }
    items
}

pub fn normalize_search_filter_key(key: &str) -> &str {
    match key.strip_prefix('-').unwrap_or(key) {
        "on" => "during",
        key => key,
    }
}

fn is_value_mutable(key: &str) -> bool {
    !matches!(normalize_search_filter_key(key), "has" | "pinned" | "author-type")
}

/// `true`, `yes`, `1` and their opposites.
pub fn boolean_value(value: &str) -> Option<bool> {
    match normalize_token(value).as_str() {
        "true" | "yes" | "1" => Some(true),
        "false" | "no" | "0" => Some(false),
        _ => None,
    }
}

fn is_every_item(value: &str, test: impl Fn(&str) -> bool) -> bool {
    let items = split_csv(value);
    !items.is_empty() && items.iter().all(|item| test(&item.to_lowercase()))
}

fn is_value_chippable(key: &str, value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() {
        return false;
    }
    match normalize_search_filter_key(key) {
        "has" => is_every_item(value, |item| normalize_has_value(item).is_some()),
        "author-type" => is_every_item(value, |item| one_of(&AUTHOR_FILTERS, item).is_some()),
        "embed-type" => is_every_item(value, |item| one_of(&EMBED_TYPE_FILTERS, item).is_some()),
        "pinned" => boolean_value(value).is_some(),
        "mature" => matches!(normalize_token(value).as_str(), "true" | "false"),
        "sort" => one_of(&SORT_FIELDS, &normalize_token(value)).is_some(),
        "order" => one_of(&SORT_ORDERS, &normalize_token(value)).is_some(),
        "scope" => split_csv(value).iter().any(|item| super::search_utils::Scope::parse(&normalize_token(item)).is_some()),
        "last" => is_duration(value),
        "before" | "after" | "during" => is_search_date_value(value),
        _ => true,
    }
}

/// `resolveMessageSearchCurrentWord`: what stands between the last space and the cursor.
pub fn resolve_current_word(value: &Wide, cursor: i32) -> Wide {
    let end = cursor.clamp(0, value.len());
    let start = value.units()[..end as usize].iter().rposition(|unit| is_space(*unit)).map_or(0, |at| at as i32 + 1);
    value.slice(start, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_text_and_phrases() {
        let found = tokenize(&"hello from:ada \"exact  words\" -has:image,link  there".into());
        assert_eq!(found.content, "hello there");
        assert_eq!(found.exact_phrases, ["exact  words"]);
        let tokens: Vec<_> = found.tokens.iter().map(|one| (one.key.as_str(), one.value.as_str(), one.exclude)).collect();
        assert_eq!(tokens, [("from", "ada", false), ("has", "image,link", true)]);
        assert_eq!((found.tokens[0].start, found.tokens[0].end), (6, 14));
    }

    #[test]
    fn a_key_without_a_value_stays_a_key() {
        let found = tokenize(&"from: has:image".into());
        assert_eq!((found.tokens.len(), found.chips.len()), (1, 3));
        let found = tokenize(&"from:  ada x".into());
        assert_eq!((found.tokens[0].value.as_str(), found.tokens[0].value_start), ("ada", 7));
        assert_eq!(found.content, "x");
        assert!(tokenize(&"http://example.com note:x".into()).tokens.is_empty());
    }

    #[test]
    fn values_that_do_not_count_are_marked() {
        let roles = |query: &str| tokenize(&query.into()).chips.iter().map(|chip| (chip.role, chip.mutable)).collect::<Vec<_>>();
        assert_eq!(roles("has:image"), [(SearchChipRole::Key, false), (SearchChipRole::Value, false)]);
        assert_eq!(roles("has:nothing"), [(SearchChipRole::Key, false), (SearchChipRole::UnappliedValue, true)]);
        assert_eq!(roles("from:x"), [(SearchChipRole::Key, false), (SearchChipRole::Value, true)]);
    }

    #[test]
    fn lists_with_quotes() {
        assert_eq!(split_csv("a, \"b, c\" ,,d\\,e"), ["a", "b, c", "d,e"]);
        assert_eq!(resolve_current_word(&"one two".into(), 6).text(), "tw");
    }
}
