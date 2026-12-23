// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/utils/GuildAcronymUtils.ts

use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use web_sys::CanvasRenderingContext2d;

const REFERENCE_ICON_SIZE_PX: f64 = 48.0;
const FONT_SIZES_PX: [f64; 6] = [18.0, 18.0, 16.0, 14.0, 12.0, 10.0];
const FIT_PADDING_PX: f64 = 4.0;
const FIT_WIDTH_RATIO: f64 = (REFERENCE_ICON_SIZE_PX - FIT_PADDING_PX * 2.0) / REFERENCE_ICON_SIZE_PX;
const MEASURE_FONT_SIZE_PX: f64 = 100.0;
const WIDTH_CACHE_CAPACITY: usize = 512;

pub const GUILD_ACRONYM_FALLBACK: &str = "?";

// What counts as a letter, a mark and one visible character is the browser's knowledge.
#[wasm_bindgen(inline_js = r#"
const POSSESSIVE_SUFFIX = /['’]s(?=\s)/gu;
const WORD_RUN = /([\p{L}\p{N}_]\p{M}*)[\p{L}\p{N}\p{M}_\u200c\u200d]*/gu;
const WHITESPACE = /\s+/gu;
let segmenter;
const segments = (text) => (segmenter ??= new Intl.Segmenter(undefined, {granularity: 'grapheme'})).segment(text);
function firstGrapheme(wordRun, leading) {
	for (const {segment} of segments(wordRun)) return segment;
	return leading;
}
export function acronym_of(name) {
	return name.replace(POSSESSIVE_SUFFIX, '').replace(WORD_RUN, firstGrapheme).replace(WHITESPACE, '');
}
export function acronym_length(acronym) {
	return [...segments(acronym)].length;
}
"#)]
extern "C" {
    fn acronym_of(name: &str) -> String;
    fn acronym_length(acronym: &str) -> usize;
}

thread_local! {
    static WIDTHS: RefCell<HashMap<String, f64>> = RefCell::default();
    static CONTEXT: RefCell<Option<Option<CanvasRenderingContext2d>>> = const { RefCell::new(None) };
}

pub fn guild_acronym(name: &str) -> String {
    acronym_of(name)
}

fn font_scale(length: usize) -> f64 {
    FONT_SIZES_PX[length.clamp(1, FONT_SIZES_PX.len()) - 1] / REFERENCE_ICON_SIZE_PX
}

fn new_context() -> Option<CanvasRenderingContext2d> {
    let window = web_sys::window()?;
    let document = window.document()?;
    let canvas: web_sys::HtmlCanvasElement = document.create_element("canvas").ok()?.dyn_into().ok()?;
    let context: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.dyn_into().ok()?;
    let family = window.get_computed_style(&document.body()?.into()).ok()??.get_property_value("font-family").ok()?;
    context.set_font(&format!("500 {MEASURE_FONT_SIZE_PX}px {family}"));
    Some(context)
}

fn width_per_em(acronym: &str) -> Option<f64> {
    if let Some(known) = WIDTHS.with_borrow(|widths| widths.get(acronym).copied()) {
        return Some(known);
    }
    // Before there is a body the next call tries again.
    web_sys::window()?.document()?.body()?;
    let context = CONTEXT.with_borrow_mut(|kept| kept.get_or_insert_with(new_context).clone())?;
    let width = context.measure_text(acronym).ok()?.width() / MEASURE_FONT_SIZE_PX;
    WIDTHS.with_borrow_mut(|widths| {
        if widths.len() >= WIDTH_CACHE_CAPACITY {
            widths.clear();
        }
        widths.insert(acronym.to_owned(), width);
    });
    Some(width)
}

fn fit(length: usize, width_per_em: Option<f64>) -> f64 {
    let scale = font_scale(length);
    let Some(width) = width_per_em.filter(|width| *width > 0.0) else { return scale };
    let most = FIT_WIDTH_RATIO / width;
    if scale <= most {
        return scale;
    }
    let sizes = FONT_SIZES_PX.iter().map(|size| size / REFERENCE_ICON_SIZE_PX);
    sizes.into_iter().find(|size| *size < scale && *size <= most).unwrap_or(most)
}

pub fn fitted_guild_acronym_font_scale(acronym: &str) -> f64 {
    fit(acronym_length(acronym), width_per_em(acronym))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_shrink_until_they_fit() {
        assert_eq!(fit(1, Some(0.7)), 18.0 / 48.0);
        assert_eq!(fit(2, None), 18.0 / 48.0);
        assert_eq!(fit(9, None), 10.0 / 48.0);
        assert_eq!(fit(3, Some(2.7)), 14.0 / 48.0);
        assert_eq!(fit(6, Some(8.0)), FIT_WIDTH_RATIO / 8.0);
    }
}
