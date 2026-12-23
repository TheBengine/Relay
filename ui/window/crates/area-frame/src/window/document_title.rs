// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/window/state/DocumentTitle.ts and hooks/useFluxerDocumentTitle.ts

use crate::awaiting::user_area::product_name;
use std::cell::RefCell;
use view::prelude::*;

#[derive(Default)]
struct Title {
    parts: Vec<Str>,
    mention_count: u32,
    has_unread: bool,
}
thread_local! { static TITLE: RefCell<Title> = RefCell::default(); }

fn with_badge(title: String, mention_count: u32, has_unread: bool) -> String {
    match (mention_count, has_unread) {
        (1.., _) => format!("({}) {title}", base::numbers::number(mention_count.into())),
        (0, true) => format!("• {title}"),
        _ => title,
    }
}

fn update(change: impl FnOnce(&mut Title)) {
    let title = TITLE.with_borrow_mut(|title| {
        change(title);
        let parts = std::iter::once(product_name()).chain(title.parts.iter().cloned());
        let whole = parts.map(|part| part.to_string()).collect::<Vec<_>>().join(" | ");
        with_badge(whole, title.mention_count, title.has_unread)
    });
    dom::document().set_title(&title);
}

/// `Relay | general | The Commons` until the answer is called, then as before.
pub fn push_document_title_parts(parts: Vec<Str>) -> impl FnOnce() {
    let mut previous = Vec::new();
    update(|title| previous = std::mem::replace(&mut title.parts, parts));
    move || update(|title| title.parts = previous)
}

pub fn set_document_title_badge(mention_count: u32, has_unread: bool) {
    update(|title| (title.mention_count, title.has_unread) = (mention_count, has_unread));
}

/// The name that stands first has changed.
pub fn refresh_document_title() {
    update(|_| ());
}

pub fn use_document_title(parts: Vec<Str>) {
    let parts: Vec<Str> = parts.iter().map(|part| Str::from(part.trim().to_string())).filter(|part| !part.is_empty()).collect();
    use_effect(parts.clone(), move || push_document_title_parts(parts));
}

#[cfg(test)]
mod tests {
    use super::with_badge;

    #[test]
    fn badge() {
        let shown = |mentions, unread| with_badge("Relay".into(), mentions, unread);
        assert_eq!([shown(0, false), shown(0, true), shown(3, true)], ["Relay", "• Relay", "(3) Relay"]);
    }
}
