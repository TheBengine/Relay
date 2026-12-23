// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/CSSHighlightSearch.ts

use view::prelude::*;
use wasm_bindgen::prelude::*;
use web::{Range, Text};

#[wasm_bindgen(inline_js = r#"
export function set_highlight_ranges(ranges) {
	if (typeof CSS === 'undefined' || !('highlights' in CSS)) return;
	CSS.highlights.clear();
	if (ranges.length > 0) CSS.highlights.set('search-highlight', new Highlight(...ranges));
}
"#)]
extern "C" {
    fn set_highlight_ranges(ranges: Vec<Range>);
}

pub fn clear_highlights() {
    set_highlight_ranges(Vec::new());
}

/// Marks every place in the texts of the elements that says it.
pub fn highlight(elements: &[HtmlElement], query: &str) {
    let query: Vec<char> = query.trim().to_lowercase().chars().collect();
    let mut ranges = Vec::new();
    if !query.is_empty() {
        elements.iter().for_each(|element| collect(element, &query, &mut ranges));
    }
    set_highlight_ranges(ranges);
}

fn collect(node: &web::Node, query: &[char], ranges: &mut Vec<Range>) {
    let mut child = node.first_child();
    while let Some(node) = child {
        match node.dyn_ref::<Text>() {
            Some(text) => ranges.extend(places(&text.data(), query).into_iter().filter_map(|(start, end)| {
                let range = dom::document().create_range().ok()?;
                range.set_start(text, start).ok()?;
                range.set_end(text, end).ok()?;
                Some(range)
            })),
            None => collect(&node, query, ranges),
        }
        child = node.next_sibling();
    }
}

/// Where it begins and ends, counted as JavaScript does.
fn places(text: &str, query: &[char]) -> Vec<(u32, u32)> {
    let mut lowered = Vec::new();
    let mut offset = 0;
    for letter in text.chars() {
        let end = offset + letter.len_utf16() as u32;
        lowered.extend(letter.to_lowercase().map(|lower| (lower, offset, end)));
        offset = end;
    }
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(window) = lowered.get(at..at + query.len()) {
        if window.iter().map(|(letter, ..)| letter).eq(query) {
            if let (Some((_, start, _)), Some((.., end))) = (window.first(), window.last()) {
                found.push((*start, *end));
            }
            at += query.len();
        } else {
            at += 1;
        }
    }
    found
}

#[test]
fn counts_as_javascript_does() {
    let query: Vec<char> = "sound".chars().collect();
    assert_eq!(places("Sound, 🔊 sounds", &query), [(0, 5), (10, 15)]);
    assert!(places("noise", &query).is_empty());
}
