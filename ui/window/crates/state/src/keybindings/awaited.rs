// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stand-ins for what other stores do not have yet, as in `channel::awaited`: a method of the store itself goes
//! before one of these, and then its lines here can go.

use crate::messaging::message_edit::MessageEditStore;
use crate::messaging::message_focus::MessageFocusStore;
use crate::read_state::read_states::ReadStatesStore;
use crate::{Channel, Message};
use base::Id;
use std::rc::Rc;

// STUB
pub trait AwaitedReadStates {
    fn has_unread(&self, _channel_id: Id) -> bool {
        false
    }
    fn get_mention_count(&self, _channel_id: Id) -> u32 {
        0
    }
    fn get_oldest_unread_jump_target_id(&self, _channel_id: Id) -> Option<Id> {
        None
    }
    /// `ReadStateCommands.bulkAckChannels`
    fn bulk_ack_channels(&self, _channel_ids: &[Id]) {}
}
impl AwaitedReadStates for ReadStatesStore {}

// STUB
pub trait AwaitedMessageEdit {
    fn get_editing_message_id(&self, _channel_id: Id) -> Option<Id> {
        None
    }
}
impl AwaitedMessageEdit for MessageEditStore {}

// STUB
pub trait AwaitedMessageFocus {
    fn get_focused_message(&self) -> Option<Rc<Message>> {
        None
    }
    fn get_focused_channel(&self) -> Option<Rc<Channel>> {
        None
    }
}
impl AwaitedMessageFocus for MessageFocusStore {}
