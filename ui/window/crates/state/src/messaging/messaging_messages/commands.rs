// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the store asks of `message_commands`, without waiting for it.

use super::PendingJumpDispatch;
use crate::messaging::channel_messages::JumpOptions;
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

// STUB until `message_commands` is there
#[cfg(not(test))]
pub fn fetch_messages(_channel_id: Id, _limit: u32, _jump: Option<JumpOptions>, _stale_refetch: bool) {}
#[cfg(not(test))]
pub fn jump_to_message(_channel_id: Id, _jump: PendingJumpDispatch) {}
