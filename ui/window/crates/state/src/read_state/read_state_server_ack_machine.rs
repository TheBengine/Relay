// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/state/read_states/ReadStateServerAckMachine.ts

use crate::read_state::read_states_shared::compare_read_state_versions;
use base::Id;

#[derive(Clone, Copy, Debug)]
pub struct ReadStateServerAckInput<'a> {
    pub message_id: Id,
    pub ack_message_id: Option<Id>,
    pub version: Option<&'a str>,
    pub server_version: Option<&'a str>,
    pub manual: bool,
    pub read_state_was_known: bool,
    pub has_mention_count: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReadStateServerAckDecision {
    IgnoreStaleVersion,
    ApplyManualAck,
    IgnoreOlderMessage,
    RefreshCurrentAck { should_update_mention_count: bool, should_refresh_unread_estimate: bool, should_notify: bool },
    AdvanceAck { should_update_mention_count: bool },
}

pub fn resolve_read_state_server_ack_decision(input: ReadStateServerAckInput) -> ReadStateServerAckDecision {
    use ReadStateServerAckDecision::*;
    if input.version.is_some() && compare_read_state_versions(input.version, input.server_version).is_lt() {
        IgnoreStaleVersion
    } else if input.manual {
        ApplyManualAck
    } else if input.ack_message_id.is_some_and(|ack| input.message_id < ack) {
        IgnoreOlderMessage
    } else if Some(input.message_id) == input.ack_message_id {
        RefreshCurrentAck {
            should_update_mention_count: input.has_mention_count,
            should_refresh_unread_estimate: input.has_mention_count,
            should_notify: !input.read_state_was_known || input.has_mention_count,
        }
    } else {
        AdvanceAck { should_update_mention_count: input.has_mention_count }
    }
}
