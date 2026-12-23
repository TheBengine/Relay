// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the store asks of `message_commands`, without waiting for it.

use super::PendingJumpDispatch;
use crate::messaging::channel_messages::JumpOptions;
#[cfg(not(test))]
use crate::messaging::message_commands::{self, FetchMessagesOptions, JumpToMessageOptions};
use base::Id;

#[cfg(test)]
thread_local! {
    /// What was asked, instead of asking it: channel, message to jump to.
    pub static ASKED: std::cell::RefCell<Vec<(Id, Option<Id>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub fn fetch_messages(channel_id: Id, _limit: u32, jump: Option<JumpOptions>, _stale_refetch: bool) {
    ASKED.with_borrow_mut(|asked| asked.push((channel_id, jump.and_then(|jump| jump.message_id))));
}
#[cfg(test)]
pub fn jump_to_message(channel_id: Id, jump: PendingJumpDispatch) {
    ASKED.with_borrow_mut(|asked| asked.push((channel_id, Some(jump.message_id))));
}

#[cfg(not(test))]
pub fn fetch_messages(channel_id: Id, limit: u32, jump: Option<JumpOptions>, stale_refetch: bool) {
    let options = FetchMessagesOptions { stale_refetch, ..Default::default() };
    message_commands::fetch_messages(channel_id, None, None, limit, jump, options);
}
#[cfg(not(test))]
pub fn jump_to_message(channel_id: Id, jump: PendingJumpDispatch) {
    message_commands::jump_to_message(JumpToMessageOptions {
        channel_id,
        message_id: jump.message_id,
        flash: jump.flash,
        offset: jump.offset,
        return_to_message_id: jump.return_to_message_id,
        return_channel_id: jump.return_channel_id,
        return_guild_id: jump.return_guild_id,
        jump_type: jump.jump_type,
        throw_on_error: false,
    });
}
