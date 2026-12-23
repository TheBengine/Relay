// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/utils/GuildAcronymUtils.ts

use std::cell::RefCell;
use std::collections::HashMap;

const GUILD_ACRONYM_REFERENCE_ICON_SIZE_PX: f64 = 48.0;
const GUILD_ACRONYM_FONT_SIZES_PX: [f64; 6] = [18.0, 18.0, 16.0, 14.0, 12.0, 10.0];
const GUILD_ACRONYM_FIT_PADDING_PX: f64 = 4.0;
const GUILD_ACRONYM_FIT_WIDTH_RATIO: f64 =
    (GUILD_ACRONYM_REFERENCE_ICON_SIZE_PX - GUILD_ACRONYM_FIT_PADDING_PX * 2.0) / GUILD_ACRONYM_REFERENCE_ICON_SIZE_PX;
const GUILD_ACRONYM_WIDTH_CACHE_CAPACITY: usize = 512;

pub const GUILD_ACRONYM_FALLBACK: &str = "?";

/// The browser knows where a letter with its marks ends, and how wide a text is.
#[cfg(target_arch = "wasm32")]
mod browser {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(inline_js = r#"
const graphemes = typeof Intl.Segmenter === 'function' ? new Intl.Segmenter(undefined, {granularity: 'grapheme'}) : null;
let context;
function first(run, leading) {
	if (graphemes) for (const {segment} of graphemes.segment(run)) return segment;
	return leading;
}
export function acronym(name) {
	return name.replace(/['’]s(?=\s)/gu, '').replace(/([\p{L}\p{N}_]\p{M}*)[\p{L}\p{N}\p{M}_\u200c\u200d]*/gu, first).replace(/\s+/gu, '');
}
export function letters(text) {
	return graphemes ? [...graphemes.segment(text)].length : Array.from(text).length;
}
export function width_per_em(text) {
	if (context === undefined) {
		if (document.body == null) return undefined;
		context = document.createElement('canvas').getContext('2d');
		if (context) context.font = `500 100px ${getComputedStyle(document.body).fontFamily}`;
	}
	return context ? context.measureText(text).width / 100 : undefined;
}
"#)]
    extern "C" {
        pub fn acronym(name: &str) -> String;
        pub fn letters(text: &str) -> usize;
        pub fn width_per_em(text: &str) -> Option<f64>;
    }
}
/// Near enough for tests.
#[cfg(not(target_arch = "wasm32"))]
mod browser {
    pub fn acronym(name: &str) -> String {
        name.replace("'s ", " ").split_whitespace().filter_map(|word| word.chars().next()).collect()
    }
    pub fn letters(text: &str) -> usize {
        text.chars().count()
    }
    pub fn width_per_em(_text: &str) -> Option<f64> {
        None
    }
}

pub fn get_guild_acronym(name: &str) -> String {
    browser::acronym(name)
}

fn font_scale(acronym_length: usize) -> f64 {
    let last = GUILD_ACRONYM_FONT_SIZES_PX.len() - 1;
    GUILD_ACRONYM_FONT_SIZES_PX[acronym_length.saturating_sub(1).min(last)] / GUILD_ACRONYM_REFERENCE_ICON_SIZE_PX
}

fn width_per_em(acronym: &str) -> Option<f64> {
    thread_local! {
        static CACHE: RefCell<HashMap<String, f64>> = RefCell::default();
    }
    if let Some(width) = CACHE.with_borrow(|cache| cache.get(acronym).copied()) {
        return Some(width);
    }
    let width = browser::width_per_em(acronym)?;
    CACHE.with_borrow_mut(|cache| {
        if cache.len() >= GUILD_ACRONYM_WIDTH_CACHE_CAPACITY {
            cache.clear();
        }
        cache.insert(acronym.to_owned(), width);
    });
    Some(width)
}

fn fit(acronym_length: usize, width_per_em: Option<f64>) -> f64 {
    let scale = font_scale(acronym_length);
    let Some(width) = width_per_em.filter(|width| *width > 0.0) else { return scale };
    let most = GUILD_ACRONYM_FIT_WIDTH_RATIO / width;
    if scale <= most {
        return scale;
    }
    let sizes = GUILD_ACRONYM_FONT_SIZES_PX.iter().map(|size| size / GUILD_ACRONYM_REFERENCE_ICON_SIZE_PX);
    sizes.into_iter().find(|size| *size < scale && *size <= most).unwrap_or(most)
}

pub fn get_fitted_guild_acronym_font_scale(acronym: &str) -> f64 {
    fit(browser::letters(acronym), width_per_em(acronym))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_acronym_is_written_smaller() {
        assert_eq!(fit(0, None), 18.0 / 48.0);
        assert_eq!(fit(9, None), 10.0 / 48.0);
        assert_eq!(fit(2, Some(2.0)), 18.0 / 48.0);
        assert_eq!(fit(2, Some(2.5)), 16.0 / 48.0);
        assert_eq!(fit(2, Some(10.0)), GUILD_ACRONYM_FIT_WIDTH_RATIO / 10.0);
    }
}
