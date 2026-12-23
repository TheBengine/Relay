// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ChannelSearchHighlight.ts and channel_search_results/useChannelSearchHighlight.ts

//! Marks the searched words inside the found messages, with the browser's own highlights.

use crate::rules::search_query_tokens::tokenize;
use editor::core::wide::Wide;
use shared::messaging::css_highlight_search::{create_ranges_for_search_terms, find_all_text_nodes, is_highlight_api_supported};
use view::prelude::*;
use view::web::{Element, Range};
use wasm_bindgen::prelude::wasm_bindgen;

const NAME: &str = "channel-search-highlight";
const SCOPE_SELECTOR: &str = "[data-search-highlight-scope=\"message\"]";

#[wasm_bindgen(inline_js = "
export function remove(name) { CSS.highlights.delete(name); }
export function put(name, ranges) { CSS.highlights.set(name, new Highlight(...ranges)); }
")]
extern "C" {
    fn remove(name: &str);
    fn put(name: &str, ranges: Vec<Range>);
}

/// The scopes that are not inside another.
fn highlight_roots(container: &Element) -> Vec<Element> {
    let Ok(found) = container.query_selector_all(SCOPE_SELECTOR) else { return Vec::new() };
    let is_outermost = |element: &Element| {
        element.parent_element().is_none_or(|parent| !matches!(parent.closest(SCOPE_SELECTOR), Ok(Some(_))))
    };
    (0..found.length()).filter_map(|at| found.item(at)?.dyn_into().ok()).filter(is_outermost).collect()
}

/// What it answers takes the marks away again.
pub fn highlight(container: &Element, query: &Wide) -> Option<impl FnOnce()> {
    if !is_highlight_api_supported() {
        return None;
    }
    let found = tokenize(query);
    let words = found.content.split(' ').filter(|word| !word.is_empty()).map(str::to_owned);
    let terms: Vec<String> = words.chain(found.exact_phrases.iter().cloned()).collect();
    if terms.is_empty() {
        return None;
    }
    let texts: Vec<_> = highlight_roots(container).iter().flat_map(find_all_text_nodes).collect();
    let ranges = create_ranges_for_search_terms(&texts, &terms);
    if !ranges.is_empty() {
        put(NAME, ranges);
    }
    Some(|| remove(NAME))
}
