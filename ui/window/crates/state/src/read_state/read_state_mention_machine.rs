// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/state/read_states/ReadStateMentionMachine.ts

#[derive(Clone, Copy, Debug, Default)]
pub struct ReadStateMentionInput {
    pub author_blocked: bool,
    pub has_user_mention: bool,
    pub has_everyone_mention: bool,
    pub has_role_mention: bool,
    pub is_private: bool,
    pub is_muted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReadStateMentionReason {
    Blocked,
    User,
    Everyone,
    Role,
    Private,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReadStateMentionModel {
    pub reason: ReadStateMentionReason,
    pub should_mention: bool,
}

pub fn resolve_read_state_mention(input: ReadStateMentionInput) -> ReadStateMentionModel {
    use ReadStateMentionReason as Reason;
    let reason = if input.author_blocked {
        Reason::Blocked
    } else if input.has_user_mention {
        Reason::User
    } else if input.has_everyone_mention {
        Reason::Everyone
    } else if input.has_role_mention {
        Reason::Role
    } else if input.is_private && !input.is_muted {
        Reason::Private
    } else {
        Reason::None
    };
    ReadStateMentionModel { reason, should_mention: !matches!(reason, Reason::Blocked | Reason::None) }
}
