// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageReply.ts

use crate::app::resettable_states::register;
use crate::messaging::awaited::*;
use crate::{messaging_messages, users, Message};
use base::Id;
use rx::{Obs, ObsMap};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct MessageReplyState {
    pub message_id: Id,
    pub mentioning: bool,
    /// The message as it was, for when it is not loaded any more.
    pub snapshot: Rc<Message>,
}

#[derive(Default)]
pub struct MessageReplyStore {
    /// By channel.
    replying_message_ids: ObsMap<Id, MessageReplyState>,
    highlight_message_id: Obs<Option<Id>>,
}

impl MessageReplyStore {
    pub fn highlight_message_id(&self) -> Option<Id> {
        self.highlight_message_id.get()
    }

    pub fn is_replying(&self, channel_id: Id, message_id: Id) -> bool {
        self.replying_message_ids.with(&channel_id, |state| state.is_some_and(|state| state.message_id == message_id))
    }

    pub fn is_highlight(&self, message_id: Id) -> bool {
        self.highlight_message_id.get() == Some(message_id)
    }

    pub fn start_reply(&self, channel_id: Id, message_id: Id, mentioning: bool) {
        let Some(message) = rx::untracked(|| messaging_messages().get_message(channel_id, message_id)) else { return };
        self.reply_to(channel_id, message, mentioning);
    }

    fn reply_to(&self, channel_id: Id, message: Rc<Message>, mentioning: bool) {
        let own = rx::untracked(|| users().current_user_id()) == Some(message.author.id);
        let mentioning = mentioning && !own && message.webhook_id.is_none();
        self.replying_message_ids.insert(channel_id, MessageReplyState { message_id: message.id, mentioning, snapshot: message });
    }

    pub fn set_mentioning(&self, channel_id: Id, mentioning: bool) {
        let current = rx::untracked(|| self.replying_message_ids.get(&channel_id));
        if let Some(current) = current {
            self.replying_message_ids.insert(channel_id, MessageReplyState { mentioning, ..current });
        }
    }

    pub fn stop_reply(&self, channel_id: Id) {
        self.replying_message_ids.remove(&channel_id);
    }

    pub fn handle_message_delete(&self, channel_id: Id, message_id: Id) {
        self.handle_message_delete_bulk(channel_id, &[message_id]);
    }

    pub fn handle_message_delete_bulk(&self, channel_id: Id, message_ids: &[Id]) {
        let current = rx::untracked(|| self.replying_message_ids.get(&channel_id));
        if current.is_some_and(|current| message_ids.contains(&current.message_id)) {
            self.replying_message_ids.remove(&channel_id);
        }
    }

    pub fn get_replying_message(&self, channel_id: Id) -> Option<MessageReplyState> {
        self.replying_message_ids.get(&channel_id)
    }

    pub fn get_referenced_message(&self, channel_id: Id) -> Option<Rc<Message>> {
        let state = self.replying_message_ids.get(&channel_id)?;
        messaging_messages().get_message(channel_id, state.message_id).or(Some(state.snapshot))
    }

    pub fn reset(&self) {
        rx::batch(|| {
            self.replying_message_ids.clear();
            self.highlight_message_id.set(None);
        });
    }
}

rx::store!(pub fn message_reply() -> MessageReplyStore = MessageReplyStore::default(););

pub fn start() {
    register("MessageReply", || message_reply().reset());
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::wire::{self, Field};

    #[test]
    fn a_webhook_is_never_mentioned() {
        let reply = MessageReplyStore::default();
        let message = |id, webhook: Option<Id>| {
            Rc::new(Message::new(&wire::Message { id: Id(id), channel_id: Id(1), webhook_id: webhook.map_or(Field::Absent, Field::Is), ..Default::default() }))
        };
        reply.reply_to(Id(1), message(5, None), true);
        assert!(reply.get_replying_message(Id(1)).unwrap().mentioning);
        reply.set_mentioning(Id(1), false);
        assert!(!reply.get_replying_message(Id(1)).unwrap().mentioning);
        reply.reply_to(Id(1), message(6, Some(Id(9))), true);
        assert!(!reply.get_replying_message(Id(1)).unwrap().mentioning);
        assert!(reply.is_replying(Id(1), Id(6)) && !reply.is_replying(Id(1), Id(5)));
        reply.handle_message_delete(Id(1), Id(5));
        assert_eq!(reply.get_referenced_message(Id(1)).map(|message| message.id), Some(Id(6)));
        reply.handle_message_delete_bulk(Id(1), &[Id(5), Id(6)]);
        assert_eq!(reply.get_replying_message(Id(1)), None);
    }
}
