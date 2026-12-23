// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/config/AuditLogConstants.ts

use base::constants::audit_log_action_type::audit_log_action_type as actions;

/// `AUDIT_LOG_TARGET_TYPES`
pub mod audit_log_target_types {
    pub const ALL: &str = "all";
    pub const GUILD: &str = "guild";
    pub const MEMBER: &str = "member";
    pub const USER: &str = "user";
    pub const ROLE: &str = "role";
    pub const CHANNEL: &str = "channel";
    pub const EMOJI: &str = "emoji";
    pub const STICKER: &str = "sticker";
    pub const INVITE: &str = "invite";
    pub const WEBHOOK: &str = "webhook";
    pub const MESSAGE: &str = "message";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditLogActionDefinition {
    pub value: u32,
    pub label: &'static str,
    pub target_type: &'static str,
}

const fn action(value: u32, label: &'static str, target_type: &'static str) -> AuditLogActionDefinition {
    AuditLogActionDefinition { value, label, target_type }
}

pub const AUDIT_LOG_ACTIONS: &[AuditLogActionDefinition] = &[
    action(actions::GUILD_UPDATE, "Community updated", audit_log_target_types::GUILD),
    action(actions::CHANNEL_CREATE, "Channel created", audit_log_target_types::CHANNEL),
    action(actions::CHANNEL_UPDATE, "Channel updated", audit_log_target_types::CHANNEL),
    action(actions::CHANNEL_DELETE, "Channel deleted", audit_log_target_types::CHANNEL),
    action(actions::CHANNEL_OVERWRITE_CREATE, "Permission override added", audit_log_target_types::CHANNEL),
    action(actions::CHANNEL_OVERWRITE_UPDATE, "Permission override updated", audit_log_target_types::CHANNEL),
    action(actions::CHANNEL_OVERWRITE_DELETE, "Permission override removed", audit_log_target_types::CHANNEL),
    action(actions::MEMBER_KICK, "Member kicked", audit_log_target_types::MEMBER),
    action(actions::MEMBER_BAN_ADD, "Member banned", audit_log_target_types::MEMBER),
    action(actions::MEMBER_BAN_REMOVE, "Member unbanned", audit_log_target_types::MEMBER),
    action(actions::MEMBER_UPDATE, "Member updated", audit_log_target_types::MEMBER),
    action(actions::MEMBER_ROLE_UPDATE, "Member roles updated", audit_log_target_types::MEMBER),
    action(actions::MEMBER_MOVE, "Member moved", audit_log_target_types::MEMBER),
    action(actions::MEMBER_DISCONNECT, "Member disconnected", audit_log_target_types::MEMBER),
    action(actions::BOT_ADD, "Bot added", audit_log_target_types::MEMBER),
    action(actions::ROLE_CREATE, "Role created", audit_log_target_types::ROLE),
    action(actions::ROLE_UPDATE, "Role updated", audit_log_target_types::ROLE),
    action(actions::ROLE_DELETE, "Role deleted", audit_log_target_types::ROLE),
    action(actions::INVITE_CREATE, "Invite created", audit_log_target_types::INVITE),
    action(actions::INVITE_DELETE, "Invite deleted", audit_log_target_types::INVITE),
    action(actions::WEBHOOK_CREATE, "Webhook created", audit_log_target_types::WEBHOOK),
    action(actions::WEBHOOK_UPDATE, "Webhook updated", audit_log_target_types::WEBHOOK),
    action(actions::WEBHOOK_DELETE, "Webhook deleted", audit_log_target_types::WEBHOOK),
    action(actions::EMOJI_CREATE, "Emoji created", audit_log_target_types::EMOJI),
    action(actions::EMOJI_UPDATE, "Emoji updated", audit_log_target_types::EMOJI),
    action(actions::EMOJI_DELETE, "Emoji deleted", audit_log_target_types::EMOJI),
    action(actions::STICKER_CREATE, "Sticker created", audit_log_target_types::STICKER),
    action(actions::STICKER_UPDATE, "Sticker updated", audit_log_target_types::STICKER),
    action(actions::STICKER_DELETE, "Sticker deleted", audit_log_target_types::STICKER),
    action(actions::MESSAGE_DELETE, "Message deleted", audit_log_target_types::MESSAGE),
    action(actions::MESSAGE_BULK_DELETE, "Messages deleted", audit_log_target_types::MESSAGE),
    action(actions::MESSAGE_PIN, "Message pinned", audit_log_target_types::MESSAGE),
    action(actions::MESSAGE_UNPIN, "Message unpinned", audit_log_target_types::MESSAGE),
    action(actions::STAGE_INSTANCE_CREATE, "Stage started", audit_log_target_types::CHANNEL),
    action(actions::STAGE_INSTANCE_UPDATE, "Stage updated", audit_log_target_types::CHANNEL),
    action(actions::STAGE_INSTANCE_DELETE, "Stage ended", audit_log_target_types::CHANNEL),
];

pub const THREAD_AUDIT_LOG_ACTIONS: &[AuditLogActionDefinition] = &[
    action(actions::THREAD_CREATE, "Thread created", audit_log_target_types::CHANNEL),
    action(actions::THREAD_UPDATE, "Thread updated", audit_log_target_types::CHANNEL),
    action(actions::THREAD_DELETE, "Thread deleted", audit_log_target_types::CHANNEL),
];

pub fn get_translated_audit_log_actions(include_threads: bool) -> Vec<AuditLogActionDefinition> {
    let threads = if include_threads { THREAD_AUDIT_LOG_ACTIONS } else { &[] };
    AUDIT_LOG_ACTIONS.iter().chain(threads).copied().collect()
}
