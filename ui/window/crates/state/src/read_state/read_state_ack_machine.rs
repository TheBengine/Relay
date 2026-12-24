// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/state/read_states/ReadStateAckMachine.ts

use base::Id;

#[derive(Clone, Copy, Debug, Default)]
pub struct ReadStateAckInput {
    pub requested_message_id: Option<Id>,
    pub last_message_id: Option<Id>,
    pub ack_message_id: Option<Id>,
    pub acked_manually: bool,
    pub messages_loaded: bool,
    pub supports_unread_tracking: bool,
    pub has_mentions: bool,
    pub has_oldest_unread_message: bool,
    pub has_sticky_unread_message: bool,
    pub local: bool,
    pub force: bool,
    pub is_explicit_user_action: bool,
    pub preserve_sticky_unread: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReadStateAckIgnoredReason {
    ManualAck,
    NotLoaded,
    Untracked,
    MissingMessage,
    OlderThanCurrentAck,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReadStateAckDecision {
    Ignored(ReadStateAckIgnoredReason),
    Ack { message_id: Id, had_mentions: bool, should_preserve_sticky_unread: bool, should_clear_manual_ack: bool },
}

pub fn resolve_read_state_ack_decision(input: ReadStateAckInput) -> ReadStateAckDecision {
    use ReadStateAckDecision::Ignored;
    let is_override = input.force || input.local || input.is_explicit_user_action;
    if !is_override && input.acked_manually {
        return Ignored(ReadStateAckIgnoredReason::ManualAck);
    }
    if !is_override && !input.messages_loaded {
        return Ignored(ReadStateAckIgnoredReason::NotLoaded);
    }
    if !is_override && !input.supports_unread_tracking {
        return Ignored(ReadStateAckIgnoredReason::Untracked);
    }
    let Some(message_id) = input.requested_message_id.or(input.last_message_id) else {
        return Ignored(ReadStateAckIgnoredReason::MissingMessage);
    };
    if !input.force && Some(message_id) < input.ack_message_id {
        return Ignored(ReadStateAckIgnoredReason::OlderThanCurrentAck);
    }
    ReadStateAckDecision::Ack {
        message_id,
        had_mentions: input.has_mentions,
        should_preserve_sticky_unread: input.preserve_sticky_unread
            && input.has_oldest_unread_message
            && !input.has_sticky_unread_message,
        should_clear_manual_ack: is_override,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ReadStateAckIgnoredReason::*;

    #[test]
    fn decides_in_order() {
        let input = ReadStateAckInput {
            last_message_id: Some(Id(9)),
            ack_message_id: Some(Id(5)),
            messages_loaded: true,
            supports_unread_tracking: true,
            has_oldest_unread_message: true,
            preserve_sticky_unread: true,
            ..Default::default()
        };
        let decide = resolve_read_state_ack_decision;
        let ack = |id, sticky, clear| ReadStateAckDecision::Ack {
            message_id: Id(id),
            had_mentions: false,
            should_preserve_sticky_unread: sticky,
            should_clear_manual_ack: clear,
        };
        let ignored = ReadStateAckDecision::Ignored;
        assert_eq!(decide(input), ack(9, true, false));
        assert_eq!(decide(ReadStateAckInput { has_sticky_unread_message: true, ..input }), ack(9, false, false));
        let manual = ReadStateAckInput { acked_manually: true, messages_loaded: false, supports_unread_tracking: false, ..input };
        assert_eq!(decide(manual), ignored(ManualAck));
        assert_eq!(decide(ReadStateAckInput { acked_manually: false, ..manual }), ignored(NotLoaded));
        assert_eq!(decide(ReadStateAckInput { supports_unread_tracking: false, ..input }), ignored(Untracked));
        assert_eq!(decide(ReadStateAckInput { local: true, ..manual }), ack(9, true, true));
        assert_eq!(decide(ReadStateAckInput { last_message_id: None, force: true, ..input }), ignored(MissingMessage));
        let older = ReadStateAckInput { requested_message_id: Some(Id(4)), is_explicit_user_action: true, ..input };
        assert_eq!(decide(older), ignored(OlderThanCurrentAck));
        assert_eq!(decide(ReadStateAckInput { force: true, ..older }), ack(4, true, true));
        assert_eq!(decide(ReadStateAckInput { requested_message_id: Some(Id(5)), ..input }), ack(5, true, false));
    }
}
