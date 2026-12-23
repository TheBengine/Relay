// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/CSSHighlightSearch.ts

//! Marks words in the page with the browser's own highlights (`::highlight(search-highlight)`), without elements.

use markdown_ast::js::trim;
use view::prelude::*;
use view::web::{Element, Node, Range, Text};
use wasm_bindgen::prelude::wasm_bindgen;

const HIGHLIGHT_NAME: &str = "search-highlight";

#[wasm_bindgen(inline_js = "
export function supported() { return typeof CSS !== 'undefined' && 'highlights' in CSS; }
export function clear_all() { CSS.highlights.clear(); }
export function set_all(name, ranges) { CSS.highlights.set(name, new Highlight(...ranges)); }
")]
extern "C" {
    fn supported() -> bool;
    fn clear_all();
    fn set_all(name: &str, ranges: Vec<Range>);
}

pub fn is_highlight_api_supported() -> bool {
    supported()
}

pub fn clear_highlights() {
    if supported() {
        clear_all();
    }
}

pub fn find_all_text_nodes(container: &Element) -> Vec<Text> {
    const SHOW_TEXT: u32 = 4;
    let walker = container
        .owner_document()
        .and_then(|document| document.create_tree_walker_with_what_to_show(container, SHOW_TEXT).ok());
    let Some(walker) = walker else { return Vec::new() };
    let next = || walker.next_node().ok().flatten();
    std::iter::from_fn(next)
        .filter(|node| !trim(&node.text_content().unwrap_or_default()).is_empty())
        .filter_map(|node| node.dyn_into().ok())
        .collect()
}

/// Lower case, and for each of its UTF-16 units where in the text the letter it came from begins and ends.
fn lower_text_with_offsets(text: &str) -> (Vec<u16>, Vec<(u32, u32)>) {
    let lowered: Vec<u16> = text.to_lowercase().encode_utf16().collect();
    let mut offsets = Vec::with_capacity(lowered.len());
    let mut offset = 0;
    if lowered.len() == base::text::utf16_len(text) {
        offsets.extend((0..lowered.len() as u32).map(|at| (at, at + 1)));
        return (lowered, offsets);
    }
    for c in text.chars() {
        let end = offset + c.len_utf16() as u32;
        let units: usize = c.to_lowercase().map(char::len_utf16).sum();
        offsets.extend(std::iter::repeat_n((offset, end), units));
        offset = end;
    }
    (lowered, offsets)
}

pub fn create_ranges_for_search_terms(nodes: &[Text], terms: &[impl AsRef<str>]) -> Vec<Range> {
    let mut clean: Vec<Vec<u16>> = Vec::new();
    for term in terms {
        let term: Vec<u16> = trim(term.as_ref()).to_lowercase().encode_utf16().collect();
        if !term.is_empty() && !clean.contains(&term) {
            clean.push(term);
        }
    }
    let mut ranges = Vec::new();
    for node in nodes {
        let (text, offsets) = lower_text_with_offsets(&node.text_content().unwrap_or_default());
        for term in &clean {
            let mut at = 0;
            while let Some(found) = text.get(at..).and_then(|rest| rest.windows(term.len()).position(|part| part == term)) {
                let first = at + found;
                at = first + term.len();
                ranges.extend(range_in(node, offsets.get(first), offsets.get(at - 1)));
            }
        }
    }
    ranges
}

fn range_in(node: &Node, first: Option<&(u32, u32)>, last: Option<&(u32, u32)>) -> Option<Range> {
    let range = node.owner_document()?.create_range().ok()?;
    range.set_start(node, first?.0).ok()?;
    range.set_end(node, last?.1).ok()?;
    Some(range)
}

pub fn create_ranges_for_section(container: &Element, query: &str) -> Vec<Range> {
    if !supported() || trim(query).is_empty() {
        return Vec::new();
    }
    create_ranges_for_search_terms(&find_all_text_nodes(container), &[query])
}

pub fn set_highlight_ranges(ranges: Vec<Range>) {
    clear_highlights();
    if supported() && !ranges.is_empty() {
        set_all(HIGHLIGHT_NAME, ranges);
    }
}
