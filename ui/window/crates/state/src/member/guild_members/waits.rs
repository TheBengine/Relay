// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stands in for files of others that are still on their way. To be deleted.

pub(crate) struct UnreadInboxVisibilityInput {
    pub unread_badges_level: Option<i64>,
    pub is_muted: bool,
    pub has_unread: bool,
    pub has_mentions: bool,
}
pub(crate) fn resolve_unread_inbox_visibility(input: UnreadInboxVisibilityInput) -> bool {
    let _ = (input.unread_badges_level, input.is_muted);
    input.has_unread || input.has_mentions
}
pub(crate) fn selected_guild_id() -> Option<base::Id> {
    None
}
