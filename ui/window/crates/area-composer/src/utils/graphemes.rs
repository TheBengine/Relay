// SPDX-License-Identifier: AGPL-3.0-or-later

use wasm_bindgen::prelude::*;

#[wasm_bindgen(inline_js = "
const segmenter = new Intl.Segmenter(undefined, {granularity: 'grapheme'});
export const split_graphemes = (text) => Array.from(segmenter.segment(text), (part) => part.segment);
")]
extern "C" {
    fn split_graphemes(text: &str) -> Vec<String>;
}

/// `Intl.Segmenter`: the signs of a text as a reader counts them.
pub fn split(text: &str) -> Vec<String> {
    split_graphemes(text)
}
