// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/blockquoteLines.ts

//! `GRAPHEME_RE` and `WORD_RE`: how far one character or one word reaches. Both patterns are
//! anchored and never need to go back, so each step here takes as much as it can.

use super::unicode_tables::*;
use crate::core::wide::is_space;

const JOINER: u32 = 0x200d;
const VIRAMAS: [u32; 6] = [0x94d, 0x9cd, 0xacd, 0xb4d, 0xc4d, 0xd4d];

fn has(table: &[(u32, u32)], code: u32) -> bool {
    let next = table.partition_point(|(first, _)| *first <= code);
    next > 0 && code <= table[next - 1].1
}

fn is_lead(unit: u16) -> bool {
    (0xd800..0xdc00).contains(&unit)
}

fn is_trail(unit: u16) -> bool {
    (0xdc00..0xe000).contains(&unit)
}

fn join(lead: u16, trail: u16) -> u32 {
    0x10000 + ((u32::from(lead) - 0xd800) << 10) + (u32::from(trail) - 0xdc00)
}

/// The character at `at` and how many units it takes; half a pair is one by itself.
pub fn code_at(text: &[u16], at: usize) -> Option<(u32, usize)> {
    let first = *text.get(at)?;
    match text.get(at + 1) {
        Some(second) if is_lead(first) && is_trail(*second) => Some((join(first, *second), 2)),
        _ => Some((first.into(), 1)),
    }
}

fn code_before(text: &[u16], at: usize) -> Option<(u32, usize)> {
    let last = *text.get(at.checked_sub(1)?)?;
    match at.checked_sub(2).and_then(|at| text.get(at)) {
        Some(lead) if is_lead(*lead) && is_trail(last) => Some((join(*lead, last), 2)),
        _ => Some((last.into(), 1)),
    }
}

/// Where characters stop that `takes` accepts; it also gets the place it stands at.
fn skip(text: &[u16], mut at: usize, takes: impl Fn(u32, usize) -> bool) -> usize {
    while let Some((code, width)) = code_at(text, at).filter(|(code, _)| takes(*code, at)) {
        debug_assert!(code <= 0x10ffff);
        at += width;
    }
    at
}

/// A sticky pattern with the `u` flag begins at the whole pair when it is put into the middle of one.
fn begin(text: &[u16], offset: i32) -> Option<usize> {
    let at = usize::try_from(offset.max(0)).ok().filter(|at| *at <= text.len())?;
    let inside_pair = at > 0 && at < text.len() && is_trail(text[at]) && is_lead(text[at - 1]);
    Some(if inside_pair { at - 1 } else { at })
}

fn is_emoji_modifier(code: u32) -> bool {
    (0x1f3fb..=0x1f3ff).contains(&code)
}

fn is_regional_indicator(code: u32) -> bool {
    (0x1f1e6..=0x1f1ff).contains(&code)
}

fn is_hangul_lead(code: u32) -> bool {
    matches!(code, 0x1100..=0x115f | 0xa960..=0xa97c)
}

fn is_hangul_vowel(code: u32) -> bool {
    matches!(code, 0x1160..=0x11a7 | 0xd7b0..=0xd7c6)
}

fn is_hangul_syllable(code: u32) -> bool {
    matches!(code, 0xac00..=0xd7a3)
}

fn is_hangul_tail(code: u32) -> bool {
    matches!(code, 0x11a8..=0x11ff | 0xd7cb..=0xd7fb)
}

fn is_indic(code: u32) -> bool {
    matches!(code, 0x900..=0xd7f)
}

/// `[\p{M}\p{Grapheme_Extend}\p{Emoji_Modifier}\u200D]`
fn extends(code: u32) -> bool {
    code == JOINER || is_emoji_modifier(code) || has(MARK, code) || has(GRAPHEME_EXTEND, code)
}

/// `(?<=\p{Extended_Pictographic}[\p{Grapheme_Extend}\p{Emoji_Modifier}]*\u200D)`
fn follows_joined_emoji(text: &[u16], at: usize) -> bool {
    let Some((JOINER, width)) = code_before(text, at) else { return false };
    let mut at = at - width;
    while let Some((code, width)) = code_before(text, at) {
        if has(EXTENDED_PICTOGRAPHIC, code) {
            return true;
        }
        if !has(GRAPHEME_EXTEND, code) && !is_emoji_modifier(code) {
            return false;
        }
        at -= width;
    }
    false
}

/// `(?<=[\u0900-\u0D7F][\p{M}\u200D]*[<viramas>][\p{M}\u200D]*)`
fn follows_virama(text: &[u16], mut at: usize) -> bool {
    let mut seen = false;
    while let Some((code, width)) = code_before(text, at) {
        if seen && is_indic(code) {
            return true;
        }
        seen |= VIRAMAS.contains(&code);
        if code != JOINER && !has(MARK, code) {
            return false;
        }
        at -= width;
    }
    false
}

fn grapheme_base(text: &[u16], at: usize) -> Option<usize> {
    let (code, width) = code_at(text, at)?;
    let next = at + width;
    if is_regional_indicator(code) {
        let second = code_at(text, next).filter(|(code, _)| is_regional_indicator(*code));
        return Some(next + second.map_or(0, |(_, width)| width));
    }
    let leads = skip(text, at, |code, _| is_hangul_lead(code));
    let vowels = skip(text, leads, |code, _| is_hangul_vowel(code));
    if vowels > leads {
        return Some(skip(text, vowels, |code, _| is_hangul_tail(code)));
    }
    if let Some((_, width)) = code_at(text, leads).filter(|(code, _)| is_hangul_syllable(*code)) {
        let vowels = skip(text, leads + width, |code, _| is_hangul_vowel(code));
        return Some(skip(text, vowels, |code, _| is_hangul_tail(code)));
    }
    if leads > at {
        return Some(leads);
    }
    let tails = skip(text, at, |code, _| is_hangul_tail(code));
    Some(if tails > at { tails } else { next })
}

/// Where the match of `GRAPHEME_RE` at `offset` ends; `offset` itself without a match.
pub fn grapheme_end(text: &[u16], offset: i32) -> i32 {
    let base = begin(text, offset).and_then(|at| grapheme_base(text, at));
    let end = base.map(|base| {
        skip(text, base, |code, at| {
            extends(code)
                || (has(EXTENDED_PICTOGRAPHIC, code) && follows_joined_emoji(text, at))
                || (is_indic(code) && follows_virama(text, at))
        })
    });
    end.map_or(offset, |end| end as i32)
}

/// `[\p{L}\p{N}\p{M}\p{Pc}]`
fn is_word(code: u32) -> bool {
    [LETTER, NUMBER, MARK, CONNECTOR].iter().any(|table| has(table, code))
}

fn is_white(code: u32) -> bool {
    u16::try_from(code).is_ok_and(is_space)
}

fn word_from(text: &[u16], at: usize) -> Option<usize> {
    let (code, width) = code_at(text, at)?;
    for script in [HAN, HIRAGANA, KATAKANA] {
        if has(script, code) {
            return Some(skip(text, at, |code, _| has(script, code)));
        }
    }
    if has(EXTENDED_PICTOGRAPHIC, code) {
        let joined = |code, at| {
            has(EXTENDED_PICTOGRAPHIC, code) && matches!(code_before(text, at), Some((JOINER, _)))
        };
        return Some(skip(text, at + width, |code, at| extends(code) || joined(code, at)));
    }
    let in_word = |code, _| is_word(code) || matches!(code, 0x200c | 0x200d);
    let mut end = skip(text, at, in_word);
    if end > at {
        // A word goes on behind an apostrophe, and a number behind its point or comma.
        while let Some((sign, 1)) = code_at(text, end) {
            let number = |found: Option<(u32, usize)>| found.is_some_and(|(code, _)| has(NUMBER, code));
            let joins = matches!(sign, 0x27 | 0x2019)
                || (matches!(sign, 0x2e | 0x2c) && number(code_before(text, end)) && number(code_at(text, end + 1)));
            let next = skip(text, end + 1, in_word);
            if !joins || next == end + 1 {
                break;
            }
            end = next;
        }
        return Some(end);
    }
    // White space is all that is left out here, and `code` is none.
    let mut end = at;
    while let Some((_, width)) = code_at(text, end).filter(|(code, _)| !is_white(*code) && !is_word(*code)) {
        end = skip(text, end + width, |code, _| has(MARK, code));
    }
    Some(end)
}

/// Where the match of `WORD_RE` at `offset` ends; `offset` itself without a match.
pub fn word_end(text: &[u16], offset: i32) -> i32 {
    let start = begin(text, offset).map(|at| skip(text, at, |code, _| is_white(code)));
    start.and_then(|start| word_from(text, start)).map_or(offset, |end| end as i32)
}

/// `WHOLE_GRAPHEME_RE`: `/[\u{10000}-\u{10FFFF}]|\p{Emoji}/u`.
pub fn is_whole_grapheme(text: &[u16]) -> bool {
    skip(text, 0, |code, _| code < 0x10000 && !has(EMOJI, code)) < text.len()
}

/// `[\p{L}\p{N}]`
pub fn is_letter_or_number(code: u32) -> bool {
    has(LETTER, code) || has(NUMBER, code)
}
