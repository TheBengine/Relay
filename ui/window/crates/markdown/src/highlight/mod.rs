// SPDX-License-Identifier: AGPL-3.0-or-later

//! Colours in code. The library and its languages are files of their own
//! (`libraries/highlight`), asked for when the first code block is shown.

mod cache;
mod languages;
mod worker_client;

pub use cache::use_highlighted_html;
pub use languages::{
    highlight_language_options, is_supported_highlight_language, resolve_highlight_language, HighlightLanguageOption,
};

/// `&`, `<` and `>` as HTML.
pub(crate) fn escape_code_html(code: &str) -> String {
    code.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
