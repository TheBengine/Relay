// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/markdown/TypedEmojiMatch.ts

use super::cut::{code_at, is_letter_or_number};
use super::markdown_spans::{analyze_composer_markdown, SourceRange};
use crate::core::wide::Wide;
use std::collections::HashSet;
use std::rc::Rc;

const COLON: u16 = b':' as u16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedEmojiMatch {
    pub start: i32,
    pub end: i32,
    pub name: Wide,
}

#[derive(Clone, Debug)]
pub struct TypedEmojiSource {
    pub source: Wide,
    pub text_ranges: Rc<[SourceRange]>,
    pub escapes: Rc<HashSet<i32>>,
}

pub fn read_typed_emoji_source(source: &Wide, parser_flags: u32) -> TypedEmojiSource {
    let analysis = analyze_composer_markdown(source, parser_flags);
    TypedEmojiSource {
        source: source.clone(),
        text_ranges: analysis.text_ranges.clone(),
        escapes: analysis.escapes.clone(),
    }
}

/// The first `/:([\p{L}\p{N}_+~.-]{2,}):/gu` at or behind `from`: where it stands, with its colons.
fn next_shortcode(text: &[u16], mut from: usize) -> Option<(usize, usize)> {
    loop {
        let start = from + text.get(from..)?.iter().position(|unit| *unit == COLON)?;
        let mut end = start + 1;
        let mut length = 0;
        while let Some((code, width)) = code_at(text, end) {
            if !is_letter_or_number(code) && !matches!(char::from_u32(code), Some('_' | '+' | '~' | '.' | '-')) {
                break;
            }
            end += width;
            length += 1;
        }
        if length >= 2 && text.get(end) == Some(&COLON) {
            return Some((start, end + 1));
        }
        from = start + 1;
    }
}

pub fn find_typed_emoji_shortcode(typed: &TypedEmojiSource, start_index: i32) -> Option<TypedEmojiMatch> {
    if !typed.source.units().contains(&COLON) {
        return None;
    }
    for range in typed.text_ranges.iter().filter(|range| range.end > start_index) {
        let text = typed.source.head(range.end);
        let mut from = range.start.max(start_index).max(0) as usize;
        while let Some((start, end)) = next_shortcode(text.units(), from) {
            let (start, end) = (start as i32, end as i32);
            if !typed.escapes.contains(&(start - 1)) {
                return Some(TypedEmojiMatch { start, end, name: text.slice(start + 1, end - 1) });
            }
            from = end as usize;
        }
    }
    None
}

pub fn find_typed_emoji_shortcodes(typed: &TypedEmojiSource) -> Vec<TypedEmojiMatch> {
    let next = |from| find_typed_emoji_shortcode(typed, from);
    std::iter::successors(next(0), |found| next(found.end)).collect()
}
