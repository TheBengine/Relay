// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/EmojiSearchIndex.ts

//! The source keeps a list of emojis for each piece of three letters to look at fewer of them; what is found is the
//! same without it, and looking at all of them is quick enough here.

use crate::emoji::emoji_types::FlatEmoji;
use std::cmp::Ordering;
use std::rc::Rc;
use ui::utils::compare_strings::compare_strings;

const BASE_MATCH_POINTS: f64 = 1.0;
const EXACT_NAME_POINTS: f64 = 4.0;
const WHOLE_WORD_POINTS: f64 = 2.0;
const NAME_PREFIX_POINTS: f64 = 1.0;
const USAGE_SCORE_PER_BOOST: f64 = 100.0;

struct EmojiSearchMeta {
    emoji: Rc<FlatEmoji>,
    primary_name: String,
    lower_primary_name: String,
    lower_names: Vec<String>,
    compact_names: Vec<String>,
    compact_keywords: Vec<String>,
}

struct SearchResult<'a> {
    meta: &'a EmojiSearchMeta,
    points: f64,
    order: usize,
}

fn compact_name(value: &str) -> String {
    value.replace(['_', ' '], "")
}

fn is_upper(units: &[u16], at: usize) -> bool {
    units.get(at).is_some_and(|unit| (u16::from(b'A')..=u16::from(b'Z')).contains(unit))
}
fn is_unit(units: &[u16], at: usize, unit: u8) -> bool {
    units.get(at) == Some(&u16::from(unit))
}
fn is_word_end(name: &[u16], at: usize) -> bool {
    at >= name.len() || is_unit(name, at, b'_') || is_upper(name, at)
}
fn is_word_start(name: &[u16], at: usize) -> bool {
    let Some(before) = at.checked_sub(1) else { return true };
    is_unit(name, before, b'_') || is_upper(name, before) || is_upper(name, at)
}

fn has_whole_word_match(name: &str, lower_name: &str, query: &str) -> bool {
    let units = |text: &str| text.encode_utf16().collect::<Vec<_>>();
    let (name, lower_name, query) = (units(name), units(lower_name), units(query));
    let found = lower_name.windows(query.len().max(1)).enumerate().filter(|(_, part)| *part == query);
    found.map(|(at, _)| at).any(|at| {
        let end = at + query.len();
        let plural = is_unit(&lower_name, end, b's') && is_word_end(&name, end + 1);
        is_word_start(&name, at) && (is_word_end(&name, end) || plural)
    })
}

fn get_match_points(meta: &EmojiSearchMeta, query: &str) -> f64 {
    let mut points = BASE_MATCH_POINTS;
    if meta.lower_primary_name == query {
        points += EXACT_NAME_POINTS;
    }
    if has_whole_word_match(&meta.primary_name, &meta.lower_primary_name, query) {
        points += WHOLE_WORD_POINTS;
    }
    if meta.lower_primary_name.starts_with(query) {
        points += NAME_PREFIX_POINTS;
    }
    points
}

fn compare_search_results(a: &SearchResult, b: &SearchResult) -> Ordering {
    let by_name = || compare_strings(&a.meta.primary_name, &b.meta.primary_name);
    b.points.total_cmp(&a.points).then_with(by_name).then(a.order.cmp(&b.order))
}

pub struct EmojiSearchIndex {
    metas: Vec<EmojiSearchMeta>,
}

impl EmojiSearchIndex {
    pub fn new(emojis: &[Rc<FlatEmoji>]) -> Self {
        let meta = |emoji: &Rc<FlatEmoji>| {
            let names: Vec<&str> = match &emoji.unicode {
                Some(unicode) if !unicode.names.is_empty() => unicode.names.to_vec(),
                _ => vec![&emoji.name],
            };
            let lower_names: Vec<String> = names.iter().map(|name| name.to_lowercase()).collect();
            let primary_name = names.first().copied().unwrap_or(&emoji.name).to_string();
            let keywords = emoji.unicode.iter().flat_map(|unicode| unicode.keywords.iter());
            EmojiSearchMeta {
                emoji: emoji.clone(),
                lower_primary_name: primary_name.to_lowercase(),
                primary_name,
                compact_names: lower_names.iter().map(|name| compact_name(name)).collect(),
                lower_names,
                compact_keywords: keywords.map(|keyword| compact_name(&keyword.to_lowercase())).collect(),
            }
        };
        Self { metas: emojis.iter().map(meta).collect() }
    }

    /// `count` 0 is all of them.
    pub fn search(
        &self,
        query: &str,
        count: usize,
        can_use: impl Fn(&FlatEmoji) -> bool,
        get_usage_score: impl Fn(&FlatEmoji) -> f64,
    ) -> Vec<Rc<FlatEmoji>> {
        let query = query.to_lowercase();
        if query.is_empty() {
            return self.metas.iter().map(|meta| meta.emoji.clone()).collect();
        }
        let compact_query = compact_name(&query);
        let exact = query.starts_with('-');
        if !exact && compact_query.is_empty() {
            return Vec::new();
        }
        let matches = |meta: &EmojiSearchMeta| {
            if exact {
                return meta.lower_names.contains(&query);
            }
            meta.compact_names.iter().chain(&meta.compact_keywords).any(|name| name.contains(&compact_query))
        };
        let found = self.metas.iter().enumerate().filter(|(_, meta)| matches(meta) && can_use(&meta.emoji));
        let mut results: Vec<SearchResult> = found
            .map(|(order, meta)| {
                let usage = (get_usage_score(&meta.emoji) / USAGE_SCORE_PER_BOOST).max(1.0);
                SearchResult { meta, points: get_match_points(meta, &query) * usage, order }
            })
            .collect();
        results.sort_by(compare_search_results);
        if count > 0 {
            results.truncate(count);
        }
        results.into_iter().map(|result| result.meta.emoji.clone()).collect()
    }
}
