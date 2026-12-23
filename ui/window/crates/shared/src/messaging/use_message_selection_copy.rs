// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useMessageSelectionCopy.ts

use super::message_copy_text_utils::fresh_attachment_urls_in_text;
use super::message_plaintext_copy_utils::build_message_plaintext_copy_text;
use super::message_selection_copy_utils::build_message_selection_copy_text;
use base::Id;
use state::Message;
use std::rc::Rc;
use view::prelude::*;

/// `useMessageSelectionCopyForMessageGetter`: for `onCopy` of the element around the messages, which also has
/// `data-message-selection-root="true"`.
pub fn message_selection_copy(get_message: impl Fn(Id) -> Option<Rc<Message>> + 'static) -> Callback<ClipboardEvent> {
    Callback::new(move |event: ClipboardEvent| {
        let Some(clipboard) = event.clipboard_data() else { return };
        let root = event.current_target();
        let window = root.owner_document().and_then(|document| document.default_view());
        let selection = window.and_then(|window| window.get_selection().ok().flatten());
        let plaintext = |id: Id| build_message_plaintext_copy_text(&get_message(id)?);
        let text = untracked(|| build_message_selection_copy_text(&root, selection.as_ref(), Some(&plaintext)));
        let fresh = match text {
            Some(text) => fresh_attachment_urls_in_text(&text),
            None => {
                let selected = selection.map(|selection| String::from(selection.to_string())).unwrap_or_default();
                let fresh = fresh_attachment_urls_in_text(&selected);
                if fresh == selected {
                    return;
                }
                fresh
            }
        };
        event.prevent_default();
        let _ = clipboard.set_data("text/plain", &fresh);
    })
}

/// `useMessageSelectionCopyForMessages`
pub fn message_selection_copy_of(messages: &[Rc<Message>]) -> Callback<ClipboardEvent> {
    let messages = messages.to_vec();
    message_selection_copy(move |id| messages.iter().rfind(|message| message.id == id).cloned())
}
