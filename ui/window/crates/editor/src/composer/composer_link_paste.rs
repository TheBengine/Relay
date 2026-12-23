// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerLinkPaste.ts

//! A web address pasted over a text makes the text a link.

use crate::core::wide::{is_space, Wide};

const MAX_PASTED_URL_LENGTH: i32 = 2048;
const MAX_WRAPPED_SELECTION_LENGTH: i32 = 1024;

fn parse_pasted_url(clipboard_text: &Wide) -> Option<Wide> {
    let candidate = clipboard_text.trim();
    let is_barred = |unit: &u16| is_space(*unit) || *unit == b'<' as u16 || *unit == b'>' as u16;
    if candidate.is_empty() || candidate.len() > MAX_PASTED_URL_LENGTH || candidate.units().iter().any(is_barred) {
        return None;
    }
    let protocol = web_sys::Url::new(&candidate.text()).ok()?.protocol();
    matches!(protocol.as_str(), "http:" | "https:").then_some(candidate)
}

fn can_wrap_selection_as_link(selected_text: &Wide) -> bool {
    !selected_text.trim().is_empty()
        && selected_text.len() <= MAX_WRAPPED_SELECTION_LENGTH
        && !["\r", "\n", "[", "]"].into_iter().any(|barred| selected_text.has(barred))
        && parse_pasted_url(selected_text).is_none()
}

pub fn resolve_pasted_link_insertion(pasted_text: &Wide, selected_text: &Wide) -> Option<Wide> {
    let url = parse_pasted_url(pasted_text).filter(|_| can_wrap_selection_as_link(selected_text))?;
    let pieces = [&Wide::from("["), selected_text, &"](<".into(), &url, &">)".into()];
    Some(pieces.into_iter().fold(Wide::default(), |all, piece| all.concat(piece)))
}
