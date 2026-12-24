// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/state/read_states/ReadStateIncomingMessageMachine.ts

use base::Id;

#[derive(Clone, Copy, Debug)]
pub struct ReadStateIncomingMessageInput {
    pub is_current_user_author: bool,
    pub automatic_ack_enabled: bool,
    pub is_at_bottom: bool,
    pub author_blocked: bool,
    pub had_unread_or_mentions: bool,
    pub message_id: Id,
    pub ack_message_id: Option<Id>,
    pub covered_by_last_message: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReadStateIncomingMessageDecision {
    AckCurrentUserMessage,
    AckAutomaticMessage,
    AckBlockedMessage,
    IgnoreBlockedMessage,
    CoveredByAck,
    RecordUnread { covered_by_last_message: bool },
}

pub fn resolve_read_state_incoming_message_decision(input: ReadStateIncomingMessageInput) -> ReadStateIncomingMessageDecision {
    use ReadStateIncomingMessageDecision::*;
    if input.is_current_user_author {
        AckCurrentUserMessage
    } else if input.automatic_ack_enabled && input.is_at_bottom {
        AckAutomaticMessage
    } else if input.author_blocked && !input.had_unread_or_mentions {
        AckBlockedMessage
    } else if input.author_blocked {
        IgnoreBlockedMessage
    } else if input.ack_message_id.is_some_and(|ack| input.message_id <= ack) {
        CoveredByAck
    } else {
        RecordUnread { covered_by_last_message: input.covered_by_last_message }
    }
}
