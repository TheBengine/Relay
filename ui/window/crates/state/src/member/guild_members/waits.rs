// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stands in for files of others that are still on their way. To be deleted.

use base::wire;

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
pub(crate) fn unread_badge_customization_enabled() -> bool {
    false
}
pub(crate) fn is_stale() -> bool {
    false
}
pub(crate) fn selected_guild_id() -> Option<base::Id> {
    None
}
pub(crate) fn register(_reset: impl Fn() + 'static) {}
pub(crate) type CustomStatus = wire::CustomStatus;
pub(crate) fn from_gateway_custom_status(payload: Option<&wire::CustomStatus>) -> Option<CustomStatus> {
    payload.cloned()
}
pub(crate) fn emit_member_list_change(_guild: base::Id, _list: &str, _user: base::Id) {}
