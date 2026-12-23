// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/utils/SearchPrivacyUtils.ts

use super::search_history::SearchHistoryEntry;
use super::search_query_parser::{as_snowflake, try_resolve_user, SearchHints};
use super::search_query_tokens::{is_quote_char, split_csv, tokenize};
use super::search_utils::{SearchSegment, SegmentKind};
use base::Str;
use editor::core::wide::Wide;
use state::user::nickname_utils::format_tag_for_streamer_mode;

fn is_user_filter(key: &str) -> bool {
    matches!(key.strip_prefix('-').unwrap_or(key), "from" | "mentions")
}

fn unquote(value: &str) -> &str {
    let value = value.trim();
    let inside = |quote| value.strip_prefix(quote).and_then(|rest: &str| rest.strip_suffix(quote));
    inside('"').or_else(|| inside('\'')).unwrap_or(value)
}

fn should_redact(value: &str) -> bool {
    let all = matches!(value.to_lowercase().as_str(), "@me" | "everyone" | "here" | "@everyone" | "@here");
    !all && as_snowflake(value).is_none()
}

fn quote_part(part: &str) -> String {
    let needs_quotes = |one: char| one.is_whitespace() || matches!(one, ',' | '\\') || is_quote_char(one);
    if !part.contains(needs_quotes) {
        return part.to_owned();
    }
    let mut quoted = String::from("\"");
    for one in part.chars() {
        if one == '\\' || is_quote_char(one) {
            quoted.push('\\');
        }
        quoted.push(one);
    }
    quoted + "\""
}

/// The names of people cut short while streaming.
pub fn format_entry_for_streamer_mode(entry: &SearchHistoryEntry) -> SearchHistoryEntry {
    let mut query = Wide::from(entry.query.as_str());
    let mut hints = entry.hints.clone().unwrap_or_default();
    let mut any_changed = false;
    for token in tokenize(&query).tokens.iter().rev().filter(|token| is_user_filter(&token.key)) {
        let mut changed = false;
        let parts: Vec<String> = split_csv(&token.value)
            .into_iter()
            .map(|part| {
                let formatted = format_tag_for_streamer_mode(&part);
                if formatted == part || !should_redact(&part) {
                    return quote_part(&part);
                }
                changed = true;
                if let Some(id) = try_resolve_user(&part, entry.hints.as_ref().unwrap_or(&SearchHints::default())) {
                    hints.users_by_tag.insert(formatted.to_string(), id);
                }
                quote_part(&formatted)
            })
            .collect();
        if changed {
            any_changed = true;
            query = query.splice(token.value_start, token.end - token.value_start, &parts.join(",").into());
        }
    }
    if !any_changed {
        return entry.clone();
    }
    SearchHistoryEntry { query: query.text(), hints: Some(hints), ts: entry.ts }
}

pub fn build_segments_from_hints(query: &Wide, hints: Option<&SearchHints>) -> Vec<SearchSegment> {
    let Some(hints) = hints else { return Vec::new() };
    let segments = tokenize(query).tokens.into_iter().filter_map(|token| {
        let value = unquote(&token.value);
        let (kind, id) = if is_user_filter(&token.key) {
            (SegmentKind::User, hints.users_by_tag.get(value)?)
        } else if token.key.trim_start_matches('-') == "in" {
            (SegmentKind::Channel, hints.channels_by_name.get(value)?)
        } else {
            return None;
        };
        let filter_key = if token.exclude { Str::from(format!("-{}", token.key)) } else { Str::from(token.key.clone()) };
        Some(SearchSegment { kind, filter_key, id: *id, display_text: token.raw.as_str().into(), start: token.start, end: token.end })
    });
    segments.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::Id;

    #[test]
    fn names_from_the_history_are_known_again() {
        let hints = SearchHints { users_by_tag: [("ada l".to_owned(), Id(7))].into(), ..Default::default() };
        let found = build_segments_from_hints(&"x -from:\"ada l\" in:room".into(), Some(&hints));
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].id, found[0].filter_key.as_str(), found[0].start, found[0].end), (Id(7), "-from", 2, 15));
        assert_eq!(quote_part("a \"b"), "\"a \\\"b\"");
    }
}
