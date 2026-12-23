// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stand-ins for what other stores do not have yet. A method of the store itself goes before one of these,
//! so each goes out of use when the store gets its own; then its lines here can go.

use crate::messaging::favorites::FavoritesStore;
use crate::messaging::messaging_drafts::MessagingDraftsStore;
use crate::messaging::messaging_messages::{MessagingMessagesStore, PendingJumpDispatch};
use crate::messaging::saved_messages::SavedMessagesStore;
use crate::Message;
use base::{wire, Id};
use std::rc::Rc;

pub struct AwaitedFavorite {
    pub channel_id: Id,
}

// STUB
pub trait AwaitedFavorites {
    fn is_channel_accessible(&self, _channel_id: Id) -> bool {
        false
    }
    fn sorted_channels(&self) -> Vec<AwaitedFavorite> {
        Vec::new()
    }
}
impl AwaitedFavorites for FavoritesStore {}

// STUB
pub trait AwaitedDrafts {
    fn delete_channel_draft(&self, _channel_id: Id) {}
}
impl AwaitedDrafts for MessagingDraftsStore {}

// STUB
pub trait AwaitedChannelDelete {
    fn handle_channel_delete(&self, _channel: &wire::Channel) {}
}
impl AwaitedChannelDelete for SavedMessagesStore {}

pub struct AwaitedMessages;
impl AwaitedMessages {
    pub fn search_from_newest(&self, _wanted: impl Fn(&Message) -> bool) -> Option<Rc<Message>> {
        None
    }
}

// STUB
pub trait AwaitedMessageReferences {
    fn handle_messages_fetch_success(&self, _messages: &[wire::Message]) {}
}
impl AwaitedMessageReferences for crate::messaging::message_references::MessageReferencesStore {}

// STUB
pub trait AwaitedMessagingMessages {
    fn version(&self) -> u32 {
        0
    }
    fn has_newest_messages(&self, _channel_id: Id) -> bool {
        false
    }
    fn get_cached_messages(&self, _channel_id: Id) -> Option<AwaitedMessages> {
        None
    }
    fn set_pending_jump_dispatch(&self, _channel_id: Id, _jump: PendingJumpDispatch) {}
    fn handle_channel_select(&self, _guild_id: Option<Id>, _channel_id: Option<Id>, _message_id: Option<Id>) {}
    fn handle_guild_threads_purged(&self, _guild_id: Id) {}
    fn handle_cleanup(&self) {}
}
impl AwaitedMessagingMessages for MessagingMessagesStore {}
