// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/message_search_bar/MessageSearchBarUtils.ts: a suggestion goes
// where the cursor stands

use super::search_query_tokens::resolve_current_word;
use super::search_utils::{SearchSegment, SegmentKind};
use base::{Id, Str};
use editor::core::wide::{is_space, Wide};

pub struct SearchTokenReplacement {
    pub text: Wide,
    pub cursor: i32,
    pub segments: Vec<SearchSegment>,
}

fn quote_value(value: &str) -> String {
    if !value.contains(['\\', '"', ' ']) {
        return value.to_owned();
    }
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `segment`: whom or what the value stands for.
pub fn replace_search_token_at_cursor(
    value: &Wide,
    cursor: i32,
    segments: &[SearchSegment],
    syntax: &str,
    token_value: &str,
    add_space_after: bool,
    segment: Option<(SegmentKind, &'static str, Id)>,
) -> SearchTokenReplacement {
    let cursor = cursor.clamp(0, value.len());
    let start = cursor - resolve_current_word(value, cursor).len();
    let after = value.tail(cursor);
    let display = Wide::from(format!("{syntax}{}", quote_value(token_value)));
    let is_followed_by_space = after.at(0).is_some_and(is_space);
    let needs_space = !is_followed_by_space && (add_space_after || !after.is_empty());
    let inserted = if needs_space { display.concat(&" ".into()) } else { display.clone() };
    let delta = inserted.len() - (cursor - start);
    let mut segments: Vec<SearchSegment> = segments
        .iter()
        .filter_map(|one| match () {
            _ if one.end <= start => Some(one.clone()),
            _ if one.start >= cursor => Some(SearchSegment { start: one.start + delta, end: one.end + delta, ..one.clone() }),
            _ => None,
        })
        .collect();
    let end = start + display.len();
    if let Some((kind, key, id)) = segment {
        segments.push(SearchSegment { kind, filter_key: Str::from(key), id, display_text: display, start, end });
    }
    segments.sort_by_key(|one| one.start);
    SearchTokenReplacement { text: value.splice(start, cursor - start, &inserted), cursor: end + i32::from(add_space_after), segments }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_suggestion_replaces_the_word() {
        let old = SearchSegment {
            kind: SegmentKind::User,
            filter_key: "from".into(),
            id: Id(1),
            display_text: "from:x".into(),
            start: 8,
            end: 14,
        };
        let user = Some((SegmentKind::User, "from", Id(2)));
        let done = replace_search_token_at_cursor(&"hi fr   from:x".into(), 5, &[old], "from:", "Ada \"L", true, user);
        assert_eq!(done.text.text(), "hi from:\"Ada \\\"L\"   from:x");
        assert_eq!((done.cursor, done.segments.len()), (18, 2));
        assert_eq!((done.segments[0].start, done.segments[0].end, done.segments[1].start), (3, 17, 20));
        let done = replace_search_token_at_cursor(&"".into(), 0, &[], "has:", "", false, None);
        assert_eq!((done.text.text().as_str(), done.cursor), ("has:", 4));
    }
}
