// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stand-ins for what other stores do not have yet. A method of the store itself goes before one of these,
//! so each goes out of use when the store gets its own; then its lines here can go.

use crate::forum::forum_read_state::ForumReadStateStore;
use crate::guild::guild_read_state::GuildReadStateStore;
use crate::messaging::messaging_drafts::MessagingDraftsStore;
use crate::notification::mention_feed::MentionFeedStore;
use crate::read_state::read_states::ReadStatesStore;
use base::{wire, Id};

// STUB
pub trait AwaitedDrafts {
    fn delete_channel_draft(&self, _channel_id: Id) {}
}
impl AwaitedDrafts for MessagingDraftsStore {}

// STUB
pub trait AwaitedChannelDelete {
    fn handle_channel_delete(&self, _channel: &wire::Channel) {}
}
impl AwaitedChannelDelete for MentionFeedStore {}

// STUB
pub trait AwaitedReadStates {
    fn ack_message_id(&self, _channel_id: Id) -> Option<Id> {
        None
    }
    fn handle_channel_create(&self, _channel: &wire::Channel) {}
    fn handle_channel_delete(&self, _channel: &wire::Channel) {}
}
impl AwaitedReadStates for ReadStatesStore {}

// STUB
pub trait AwaitedGuildReadState {
    fn handle_generic_update(&self, _channel_id: Id) {}
    fn handle_channel_delete(&self, _channel_id: Id) {}
}
impl AwaitedGuildReadState for GuildReadStateStore {}

// STUB
pub trait AwaitedForumReadState {
    fn purge_guild(&self, _guild_id: Id) {}
}
impl AwaitedForumReadState for ForumReadStateStore {}
