// SPDX-License-Identifier: AGPL-3.0-or-later

//! Nothing that is typed in the search field may stop the window.

use super::search_dates::{is_duration, is_search_date_value, match_search_date_words, parse_duration, resolve_search_date_period, split_range};
use super::search_query_tokens::{normalize_token, resolve_current_word, split_csv, tokenize};
use base::random_text::survives;
use editor::core::wide::Wide;

const PIECES: &[&str] = &["from:", "in:", "-from:", "has:", "before:", "during:", "\"", "“", "”", "\\", ",", "..", "2026-12-23", "2026-13-99", "2026", "99999999999", "today", "yesterday", "last week", "3d", "9999999999999h", "1.5m", "-", ":", "monday", "january 32", "12/24/2026", "a b", "@", "#general"];

#[test]
fn any_query() {
    survives(4_000, PIECES, 8, |text, random| {
        let wide = Wide::from(text);
        tokenize(&wide);
        resolve_current_word(&wide, random.below(text.encode_utf16().count() + 1) as i32);
        split_csv(text);
        normalize_token(text);
        split_range(text);
        is_search_date_value(text);
        parse_duration(text);
        is_duration(text);
        resolve_search_date_period(text, 1.7e12);
        match_search_date_words(text, 5, 1.7e12);
    });
}
