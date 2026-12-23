// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/state/read_states/ReadStateEntryStatusMachine.ts

use base::Id;

#[derive(Clone, Copy, Debug, Default)]
pub struct ReadStateEntryStatusInput {
    pub supports_unread_tracking: bool,
    pub has_blocked_direct_message_recipient: bool,
    pub last_message_id: Option<Id>,
    pub ack_message_id: Option<Id>,
    pub ack_timestamp: f64,
    pub last_message_timestamp: f64,
    pub mention_count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReadStateEntryStatusValue {
    Untracked,
    Blocked,
    Read,
    Unread,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReadStateEntryStatusModel {
    pub state: ReadStateEntryStatusValue,
    pub can_be_unread: bool,
    pub supports_mentions: bool,
    pub has_unread: bool,
    pub has_mentions: bool,
    pub is_unread_or_mentioned: bool,
}

fn is_unread(input: &ReadStateEntryStatusInput) -> bool {
    match input.last_message_id {
        None => false,
        Some(_) if input.ack_message_id.is_some() => input.ack_message_id < input.last_message_id,
        Some(_) => input.ack_timestamp < input.last_message_timestamp,
    }
}

pub fn resolve_read_state_entry_status(input: ReadStateEntryStatusInput) -> ReadStateEntryStatusModel {
    use ReadStateEntryStatusValue::*;
    let state = if !input.supports_unread_tracking {
        Untracked
    } else if input.has_blocked_direct_message_recipient {
        Blocked
    } else if is_unread(&input) {
        Unread
    } else {
        Read
    };
    let has_mentions = input.mention_count > 0;
    let supports_mentions = has_mentions && !matches!(state, Untracked | Blocked);
    let has_unread = state == Unread;
    ReadStateEntryStatusModel {
        state,
        can_be_unread: state != Untracked,
        supports_mentions,
        has_unread,
        has_mentions,
        is_unread_or_mentioned: has_unread || supports_mentions,
    }
}
