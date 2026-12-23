// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageEdit.ts

use crate::app::resettable_states::register;
use base::{Id, Str};
use rx::{Disposer, ObsMap};

const MESSAGE_EDIT_STORAGE_KEY: &str = "MessageEdit";

#[derive(Default)]
pub struct MessageEditStore {
    /// By channel.
    editing_message_ids: ObsMap<Id, Id>,
    /// By message.
    editing_contents: ObsMap<Id, Str>,
}

impl MessageEditStore {
    pub fn start_editing(&self, channel_id: Id, message_id: Id, initial_content: &str) {
        rx::batch(|| {
            self.editing_message_ids.insert(channel_id, message_id);
            self.editing_contents.insert(message_id, initial_content.to_string().into());
        });
    }

    pub fn stop_editing(&self, channel_id: Id) {
        self.editing_message_ids.remove(&channel_id);
    }

    pub fn is_editing(&self, channel_id: Id, message_id: Id) -> bool {
        self.get_editing_message_id(channel_id) == Some(message_id)
    }

    pub fn get_editing_message_id(&self, channel_id: Id) -> Option<Id> {
        self.editing_message_ids.get(&channel_id)
    }

    pub fn set_editing_content(&self, channel_id: Id, message_id: Id, content: &str) {
        if rx::untracked(|| self.is_editing(channel_id, message_id)) {
            self.editing_contents.insert(message_id, content.to_string().into());
        }
    }

    pub fn get_editing_content(&self, channel_id: Id, message_id: Id) -> Option<Str> {
        self.is_editing(channel_id, message_id).then(|| self.get_draft_content(message_id)).flatten()
    }

    pub fn get_draft_content(&self, message_id: Id) -> Option<Str> {
        self.editing_contents.get(&message_id)
    }

    pub fn clear_draft_content(&self, message_id: Id) {
        self.editing_contents.remove(&message_id);
    }

    /// Calls `callback` now and whenever another message is edited, or none.
    pub fn subscribe(&'static self, callback: impl Fn() + 'static) -> Disposer {
        callback();
        let entries = || self.editing_message_ids.with_all(|all| all.iter().map(|(channel, message)| (*channel, *message)).collect::<Vec<_>>());
        rx::reaction(entries, move |_, _| callback())
    }

    pub fn reset(&self) {
        rx::batch(|| {
            self.editing_message_ids.clear();
            self.editing_contents.clear();
        });
    }
}

rx::store!(pub fn message_edit() -> MessageEditStore = MessageEditStore::default(););

pub fn start() {
    host::storage::app().remove(MESSAGE_EDIT_STORAGE_KEY);
    register("MessageEdit", || message_edit().reset());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_outlives_the_editing() {
        let edit = MessageEditStore::default();
        let (channel, message) = (Id(1), Id(2));
        edit.set_editing_content(channel, message, "nothing");
        assert_eq!(edit.get_draft_content(message), None);
        edit.start_editing(channel, message, "a");
        edit.set_editing_content(channel, message, "ab");
        assert_eq!(edit.get_editing_content(channel, message).as_deref(), Some("ab"));
        edit.stop_editing(channel);
        assert_eq!((edit.get_editing_content(channel, message), edit.get_draft_content(message).as_deref()), (None, Some("ab")));
    }
}
