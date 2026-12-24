// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/utils/GuildModerationCapabilityUtils.ts

use crate::guild::guild::Guild;
use crate::member::guild_member::GuildMember;
use crate::permissions::permission::On;
use crate::permissions::permission_utils::{self, use_role_hierarchy, RoleHierarchy};
use crate::user::user::User;
use base::{Id, Permissions};
use std::rc::Rc;

#[derive(Clone)]
pub struct GuildMemberModerationCapabilities {
    pub can_kick: bool,
    pub can_ban: bool,
    pub can_timeout: bool,
    pub can_manage_nicknames: bool,
    /// `can_manage_target(user)`.
    pub hierarchy: RoleHierarchy,
    pub guild: Option<Rc<Guild>>,
}

/// Reads the stores: ask anew at each drawing.
pub fn use_guild_member_moderation_capabilities(
    guild_id: Option<Id>,
    user: &User,
    is_current_user: bool,
    member: Option<&GuildMember>,
) -> GuildMemberModerationCapabilities {
    let guild = guild_id.and_then(|id| crate::guilds().get_guild(id));
    let hierarchy = use_role_hierarchy(guild.as_ref());
    let can = |permission| guild_id.is_some_and(|id| crate::permission().can(permission, On::Guild(id)));
    let can_manage_target = hierarchy.can_manage_target(user.id);
    let can_moderate_target = !is_current_user && can_manage_target;
    let target_is_administrator =
        guild.as_ref().is_some_and(|guild| permission_utils::can(Permissions::ADMINISTRATOR, user.id, guild, None, None));
    let can_manage_nicknames = member.is_some_and(|member| {
        is_current_user && can(Permissions::CHANGE_NICKNAME) && !member.is_timed_out()
            || can(Permissions::MANAGE_NICKNAMES) && can_manage_target
    });
    GuildMemberModerationCapabilities {
        can_kick: can_moderate_target && can(Permissions::KICK_MEMBERS),
        can_ban: can_moderate_target && can(Permissions::BAN_MEMBERS),
        can_timeout: can_moderate_target && can(Permissions::MODERATE_MEMBERS) && !target_is_administrator,
        can_manage_nicknames,
        hierarchy,
        guild,
    }
}
