// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/UnreadInboxVisibility.ts

use base::constants::notification_constants::message_notifications;

#[derive(Clone, Copy, Debug)]
pub struct UnreadInboxVisibilityInput {
    pub unread_badges_level: Option<i64>,
    pub is_muted: bool,
    pub has_unread: bool,
    pub has_mentions: bool,
}

pub fn resolve_unread_inbox_visibility(input: UnreadInboxVisibilityInput) -> bool {
    if !input.has_unread && !input.has_mentions {
        return false;
    }
    if input.unread_badges_level == Some(message_notifications::NO_MESSAGES) {
        return false;
    }
    if input.has_mentions {
        return true;
    }
    !input.is_muted && input.unread_badges_level != Some(message_notifications::ONLY_MENTIONS)
}
