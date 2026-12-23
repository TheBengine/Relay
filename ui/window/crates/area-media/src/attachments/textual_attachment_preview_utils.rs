// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/embeds/attachments/TextualAttachmentPreviewUtils.ts and TextualAttachmentPreviewFetch.ts

use crate::messaging::attachment_preview_utils::{extension_of, get_language_from_attachment, TEXT_PREVIEW_MAX_BYTES};
use base::wire::Attachment;
use markdown::highlight::is_supported_highlight_language;
use std::cell::RefCell;
use std::collections::HashMap;
use view::prelude::*;
use wasm_bindgen_futures::JsFuture;

pub const PREVIEW_LIMIT_KB: u32 = (TEXT_PREVIEW_MAX_BYTES / 1024.0) as u32;
pub const DEFAULT_PREVIEW_LINES: usize = 6;
pub const MAX_EXPANDED_PREVIEW_LINES: usize = 100;

thread_local! {
    static EXPANDED: RefCell<HashMap<base::Id, bool>> = RefCell::default();
}

/// Whether the text of this file was unfolded when it was last on the screen.
pub fn was_expanded(attachment: base::Id) -> bool {
    EXPANDED.with_borrow(|all| all.get(&attachment).copied().unwrap_or(false))
}
pub fn remember_expanded(attachment: base::Id, is_expanded: bool) {
    EXPANDED.with_borrow_mut(|all| all.insert(attachment, is_expanded));
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PreviewError {
    Size,
    Network,
}

/// `idle` and `loading` look the same.
#[derive(Clone, Debug, PartialEq)]
pub enum PreviewStatus {
    Loading,
    Loaded,
    Error(PreviewError),
}

pub fn infer_language_code(attachment: &Attachment) -> Str {
    if let Some(language) = get_language_from_attachment(attachment) {
        return language.into();
    }
    match extension_of(&attachment.filename) {
        extension if extension.trim().is_empty() => "plaintext".into(),
        extension => extension.trim().to_owned().into(),
    }
}

pub fn get_initial_selected_language(inferred: &Str) -> Str {
    if is_supported_highlight_language(inferred) { inferred.clone() } else { "plaintext".into() }
}

/// `split(/\r\n|\r|\n/)`
pub fn lines_of(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(['\r', '\n']) {
        let (line, after) = rest.split_at(at);
        lines.push(line);
        rest = after.strip_prefix("\r\n").or_else(|| after.get(1..)).unwrap_or_default();
    }
    lines.push(rest);
    lines
}

pub fn get_line_count(text: Option<&str>) -> usize {
    text.filter(|text| !text.is_empty()).map_or(0, |text| lines_of(text).len())
}

/// The text at `url`, unless it is too much for a preview.
pub async fn fetch_textual_preview_text(url: &str) -> Result<String, PreviewError> {
    let failed = |error: JsValue| {
        web_sys::console::warn_2(&"[textual-attachment-preview] Unable to load attachment preview".into(), &error);
        PreviewError::Network
    };
    let response = JsFuture::from(dom::window().fetch_with_str(url)).await.map_err(failed)?;
    let response: web_sys::Response = response.dyn_into().map_err(failed)?;
    if !response.ok() {
        return Err(failed(response.status().into()));
    }
    let length = response.headers().get("content-length").ok().flatten().and_then(|length| length.parse::<f64>().ok());
    if length.is_some_and(|length| length > TEXT_PREVIEW_MAX_BYTES) {
        return Err(PreviewError::Size);
    }
    let bytes = JsFuture::from(response.array_buffer().map_err(failed)?).await.map_err(failed)?;
    let bytes = js_sys::Uint8Array::new(&bytes);
    if f64::from(bytes.length()) > TEXT_PREVIEW_MAX_BYTES {
        return Err(PreviewError::Size);
    }
    let text = String::from_utf8_lossy(&bytes.to_vec()).into_owned();
    Ok(text.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        assert_eq!(lines_of("a\r\nb\rc\n\nd"), ["a", "b", "c", "", "d"]);
        assert_eq!(lines_of("a\n"), ["a", ""]);
        assert_eq!((get_line_count(None), get_line_count(Some("")), get_line_count(Some("ø\n"))), (0, 0, 2));
    }
}
