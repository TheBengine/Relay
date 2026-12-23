// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/MessageContextMenu.tsx

//! The text that was selected when the menu opened stays selected while it is open.

use base::Str;
use shared::messaging::message_plaintext_copy_utils::build_message_plaintext_copy_text;
use shared::messaging::message_selection_copy_utils::{build_message_selection_copy_text_for_range, get_message_selection_root};
use state::{messaging_messages, Message};
use std::rc::Rc;
use view::prelude::*;
use view::web::Range;

fn selection() -> Option<web::Selection> {
    dom::window().get_selection().ok().flatten()
}

fn text_of(range: &Range) -> String {
    String::from(range.to_string()).trim().to_string()
}

/// What copying the messages would give, else the bare text.
fn normalize(range: &Range, fallback: String, message: &Rc<Message>) -> Str {
    let root = range.common_ancestor_container().ok().and_then(|node| get_message_selection_root(Some(&node)));
    let plaintext = |id| {
        let selected = if id == message.id { Some(message.clone()) } else { messaging_messages().get_message(message.channel_id, id) };
        build_message_plaintext_copy_text(&selected?)
    };
    let text = root.and_then(|root| untracked(|| build_message_selection_copy_text_for_range(&root, range, Some(&plaintext))));
    text.unwrap_or(fallback).into()
}

fn snapshot(message: &Rc<Message>) -> (Str, Option<Range>) {
    let Some(selection) = selection().filter(|selection| selection.range_count() > 0) else { return Default::default() };
    let text = String::from(selection.to_string()).trim().to_string();
    if text.is_empty() {
        return Default::default();
    }
    match selection.get_range_at(0) {
        Ok(range) => {
            let range = range.clone_range();
            (normalize(&range, text, message), Some(range))
        }
        Err(_) => (text.into(), None),
    }
}

pub fn use_kept_selection(message: &Rc<Message>) -> Str {
    let message = message.clone();
    let kept = use_ref(|| None::<Range>);
    let text = use_state(with!((message) move || {
        let (text, range) = snapshot(&message);
        kept.set(range);
        text
    }));
    let restoring = use_ref(|| false);
    let restore = with!((message) move || {
        let (Some(saved), Some(selection)) = (kept.get(), selection()) else { return };
        let shown = saved.clone_range();
        let stored = shown.clone_range();
        restoring.set(true);
        let restored = selection.remove_all_ranges().and_then(|()| selection.add_range(&shown)).is_ok();
        if restored {
            let raw = text_of(&stored);
            text.set(if raw.is_empty() { Str::default() } else { normalize(&stored, raw, &message) });
        }
        kept.set(restored.then_some(stored));
        view::next_frame(move || restoring.set(false));
    });
    use_layout_effect((), with!((restore) move || restore()));
    use_effect((), with!((message) move || {
        Listener::new(&dom::document(), "selectionchange", move |_: web::Event| {
            if restoring.get() {
                return;
            }
            let (selected, range) = snapshot(&message);
            if !selected.is_empty() {
                kept.set(range);
                text.set(selected);
            } else if kept.with(Option::is_some) {
                restore();
            } else {
                text.set(Str::default());
            }
        })
    }));
    text.get()
}
