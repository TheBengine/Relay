// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/markdown/renderers/common/CodeElements.tsx

//! Formulas: KaTeX itself, fetched with its style sheet when the first formula is shown.

use base::constants::limit_constants::{
    MAX_KATEX_RENDER_CONTROL_SEQUENCE_COUNT, MAX_KATEX_RENDER_SOURCE_LENGTH,
};
use base::text::utf16_len;
use rx::Obs;
use view::dom::own_file;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(inline_js = r#"
let loading = null, katex = null;
export function katex_load(style, script, done) {
	loading ??= (async () => {
		const sheet = new Promise((resolve, reject) => {
			const link = document.createElement('link');
			link.rel = 'stylesheet'; link.href = style; link.onload = resolve; link.onerror = reject;
			document.head.append(link);
		});
		await Promise.all([import(script), sheet]);
		katex = globalThis.katex;
	})();
	loading.then(done, (error) => console.error('KaTeX did not load', error));
}
// What came out, or why nothing did: '' for a formula that is written wrong.
export function katex_draw(source, maxExpand, failed) {
	try {
		return katex.renderToString(source, {displayMode: true, throwOnError: true, trust: false, maxExpand, strict: false, output: 'html'});
	} catch (error) {
		if (!(error instanceof katex.ParseError)) { console.error('KaTeX rendering error:', error); failed(String(error.message || '')); }
		return undefined;
	}
}
"#)]
extern "C" {
    fn katex_load(style: &str, script: &str, done: &js_sys::Function);
    fn katex_draw(source: &str, max_expand: u32, failed: &mut dyn FnMut(String)) -> Option<String>;
}

const MAX_EXPAND: u32 = 512;

thread_local! {
    static LOADED: Obs<bool> = Obs::new(false);
}

pub(super) enum Drawn {
    Html(String),
    /// Not a formula: shown as it was written.
    Wrong,
    Failed(String),
}

/// `\name` or a backslash and one other character, as the source counts them.
fn count_control_sequences(source: &str) -> usize {
    let mut count = 0;
    let mut rest = source.chars().peekable();
    while let Some(c) = rest.next() {
        if c != '\\' {
            continue;
        }
        match rest.peek() {
            None | Some('\n' | '\r' | '\u{2028}' | '\u{2029}') => continue,
            Some(c) if c.is_ascii_alphabetic() || *c == '@' => {
                while rest.next_if(|c| c.is_ascii_alphabetic() || *c == '@').is_some() {}
            }
            Some(_) => {
                rest.next();
            }
        }
        count += 1;
    }
    count
}

pub(super) fn is_small_enough(source: &str) -> bool {
    utf16_len(source) <= MAX_KATEX_RENDER_SOURCE_LENGTH as usize
        && count_control_sequences(source) <= MAX_KATEX_RENDER_CONTROL_SEQUENCE_COUNT as usize
}

pub(super) fn is_loaded() -> bool {
    LOADED.with(Obs::get)
}

pub(super) fn load() {
    let done = wasm_bindgen::closure::Closure::once_into_js(|| LOADED.with(|loaded| loaded.set(true)));
    katex_load(&own_file("katex/katex.css"), &own_file("katex/katex.min.js"), &done.into());
}

pub(super) fn draw(source: &str) -> Drawn {
    let mut why = None;
    match katex_draw(source, MAX_EXPAND, &mut |message| why = Some(message)) {
        Some(html) => Drawn::Html(html),
        None => why.map_or(Drawn::Wrong, Drawn::Failed),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn control_sequences() {
        assert_eq!(super::count_control_sequences(r"\frac{a}{b} \\ \{x\} \a@b \"), 5);
        assert_eq!(super::count_control_sequences("\\\n\\\\a"), 1);
    }
}
