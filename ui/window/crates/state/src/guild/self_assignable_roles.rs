// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/utils/SelfAssignableRoles.ts and packages/constants/src/SelfAssignableRoleRules.ts

#[allow(unused_imports)]
use crate::guild::pending::*;
use crate::guild::guild::{Guild, SelfAssignableRole, SelfAssignableRoleSection};
use crate::guild::guild_role::GuildRole;
use crate::permissions::permission::On;
use base::constants::channel_constants::channel_overwrite_types;
use base::constants::guild_constants::guild_features;
use base::{Id, Permissions, Str};
use std::collections::HashSet;
use std::rc::Rc;

const SELF_ASSIGNABLE_BLOCKED_PERMISSIONS: Permissions = Permissions::of(&[
    Permissions::KICK_MEMBERS,
    Permissions::BAN_MEMBERS,
    Permissions::ADMINISTRATOR,
    Permissions::MANAGE_CHANNELS,
    Permissions::MANAGE_GUILD,
    Permissions::VIEW_AUDIT_LOG,
    Permissions::MANAGE_MESSAGES,
    Permissions::MENTION_EVERYONE,
    Permissions::MUTE_MEMBERS,
    Permissions::DEAFEN_MEMBERS,
    Permissions::MOVE_MEMBERS,
    Permissions::MANAGE_NICKNAMES,
    Permissions::MANAGE_ROLES,
    Permissions::MANAGE_WEBHOOKS,
    Permissions::MANAGE_EXPRESSIONS,
    Permissions::MODERATE_MEMBERS,
    Permissions::PIN_MESSAGES,
    Permissions::BYPASS_SLOWMODE,
    Permissions::MODERATE_STAGE,
    Permissions::PRIORITY_SPEAKER,
    Permissions::CREATE_EXPRESSIONS,
    Permissions::UPDATE_RTC_REGION,
    Permissions::MANAGE_THREADS,
]);
const MODERATOR_PERMISSIONS: Permissions = Permissions::of(&[
    Permissions::ADMINISTRATOR,
    Permissions::KICK_MEMBERS,
    Permissions::BAN_MEMBERS,
    Permissions::MODERATE_MEMBERS,
    Permissions::MANAGE_NICKNAMES,
    Permissions::MANAGE_ROLES,
]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfAssignableRoleBlock {
    ElevatedPermissions,
    AboveModeratorRoles,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelfAssignableRoleContext {
    pub lowest_moderator_role: Option<Rc<GuildRole>>,
    pub role_ids_with_blocked_overwrites: HashSet<Id>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AvailableSelfAssignableRole {
    pub role: Rc<GuildRole>,
    pub description: Str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AvailableSelfAssignableRoleSection {
    pub section: SelfAssignableRoleSection,
    pub roles: Vec<AvailableSelfAssignableRole>,
}

fn can_role_be_self_assignable(permissions: Permissions) -> bool {
    !permissions.has_any(SELF_ASSIGNABLE_BLOCKED_PERMISSIONS)
}

fn ranks_at_or_above(role: &GuildRole, other: &GuildRole) -> bool {
    role.position > other.position || role.position == other.position && role.id <= other.id
}

pub fn holds_role_outside(member_role_ids: &[Id], excluded: &HashSet<Id>) -> bool {
    member_role_ids.iter().any(|id| !excluded.contains(id))
}

#[derive(Clone, Debug, PartialEq)]
pub enum SelfAssignableRolePick {
    Allowed { replaced_role_ids: Vec<Id> },
    Refused { max_roles: u32 },
}

pub fn evaluate_self_assignable_role_pick(
    section_role_ids: &[Id],
    max_roles: Option<u32>,
    role_id: Id,
    has_role: impl Fn(Id) -> bool,
) -> SelfAssignableRolePick {
    let held_others: Vec<Id> = section_role_ids.iter().copied().filter(|id| *id != role_id && has_role(*id)).collect();
    match max_roles {
        Some(1) => SelfAssignableRolePick::Allowed { replaced_role_ids: held_others },
        Some(max_roles) if !has_role(role_id) && held_others.len() >= max_roles as usize => {
            SelfAssignableRolePick::Refused { max_roles }
        }
        _ => SelfAssignableRolePick::Allowed { replaced_role_ids: Vec::new() },
    }
}

pub fn resolve_self_assignable_roles(guild: &Guild, roles: &[SelfAssignableRole]) -> Vec<AvailableSelfAssignableRole> {
    let known = |role: &SelfAssignableRole| {
        let found = guild.role(role.id).filter(|role| !role.is_everyone())?;
        Some(AvailableSelfAssignableRole { role: found, description: role.description.clone() })
    };
    roles.iter().filter_map(known).collect()
}

pub fn get_self_assignable_role_context(guild: &Guild) -> SelfAssignableRoleContext {
    let mut lowest: Option<&Rc<GuildRole>> = None;
    for role in guild.roles.values() {
        if role.id == guild.id || !role.permissions.has_any(MODERATOR_PERMISSIONS) {
            continue;
        }
        if lowest.is_none_or(|lowest| ranks_at_or_above(lowest, role)) {
            lowest = Some(role);
        }
    }
    let channels = crate::channels().get_guild_channels(guild.id);
    let rules = channels.iter().flat_map(|channel| channel.permission_overwrites.iter());
    let blocked = rules
        .filter(|rule| rule.r#type == channel_overwrite_types::ROLE && !can_role_be_self_assignable(rule.allow))
        .map(|rule| rule.id);
    SelfAssignableRoleContext { lowest_moderator_role: lowest.cloned(), role_ids_with_blocked_overwrites: blocked.collect() }
}

pub fn get_role_self_assignable_block(role: &GuildRole, context: &SelfAssignableRoleContext) -> Option<SelfAssignableRoleBlock> {
    if !can_role_be_self_assignable(role.permissions) || context.role_ids_with_blocked_overwrites.contains(&role.id) {
        return Some(SelfAssignableRoleBlock::ElevatedPermissions);
    }
    let lowest = context.lowest_moderator_role.as_ref()?;
    ranks_at_or_above(role, lowest).then_some(SelfAssignableRoleBlock::AboveModeratorRoles)
}

pub fn get_available_self_assignable_role_sections(guild: &Guild) -> Vec<AvailableSelfAssignableRoleSection> {
    let available = |section: &SelfAssignableRoleSection| AvailableSelfAssignableRoleSection {
        section: section.clone(),
        roles: resolve_self_assignable_roles(guild, &section.roles),
    };
    guild.self_assignable_role_sections.iter().map(available).collect()
}

pub fn get_self_assignable_role_ids(guild: &Guild) -> HashSet<Id> {
    guild.self_assignable_role_sections.iter().flat_map(|section| section.roles.iter().map(|role| role.id)).collect()
}

pub fn is_role_self_assignable(guild: &Guild, role_id: Id) -> bool {
    self_assignable_roles_offered(guild) && get_self_assignable_role_ids(guild).contains(&role_id)
}

pub fn get_visible_self_assignable_role_sections(guild: &Guild, member_role_ids: &[Id]) -> Vec<AvailableSelfAssignableRoleSection> {
    let context = get_self_assignable_role_context(guild);
    let mut sections = get_available_self_assignable_role_sections(guild);
    sections.retain_mut(|entry| {
        let required = &entry.section.required_role_ids;
        entry.roles.retain(|entry| get_role_self_assignable_block(&entry.role, &context).is_none());
        (required.is_empty() || required.iter().any(|id| member_role_ids.contains(id))) && !entry.roles.is_empty()
    });
    sections
}

pub fn has_available_self_assignable_roles(guild: &Guild) -> bool {
    let me = crate::users().current_user_id().and_then(|me| crate::guild_members().get_member(guild.id, me));
    let held = me.map(|member| member.roles.clone()).unwrap_or_default();
    !get_visible_self_assignable_role_sections(guild, &held).is_empty()
}

pub fn self_assignable_roles_offered(guild: &Guild) -> bool {
    guild.has_feature(guild_features::SELF_ASSIGNABLE_ROLES_ENABLED)
}

pub fn can_manage_self_assignable_roles(guild_id: Id) -> bool {
    crate::permission().can(Permissions::MANAGE_GUILD | Permissions::MANAGE_ROLES, On::Guild(guild_id))
}

pub fn can_edit_self_assignable_roles(guild_id: Id) -> bool {
    crate::self_assignable_roles_rollout().is_active_in(Some(guild_id)) && can_manage_self_assignable_roles(guild_id)
}

pub fn should_show_self_assignable_roles_entry(guild: &Guild) -> bool {
    self_assignable_roles_offered(guild)
        && !guild.visiting
        && (can_edit_self_assignable_roles(guild.id) || has_available_self_assignable_roles(guild))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_may_take_a_role() {
        let role = |id, position, permissions| {
            let role = base::wire::Role {
                id: Id(id),
                position: base::wire::Field::Is(position),
                permissions: base::wire::Field::Is(permissions),
                ..Default::default()
            };
            GuildRole::new(Id(1), &role)
        };
        let context = SelfAssignableRoleContext {
            lowest_moderator_role: Some(Rc::new(role(5, 3, Permissions::KICK_MEMBERS))),
            role_ids_with_blocked_overwrites: HashSet::from([Id(6)]),
        };
        let block = |role: GuildRole| get_role_self_assignable_block(&role, &context);
        assert_eq!(block(role(9, 3, Permissions::NONE)), None);
        assert_eq!(block(role(4, 3, Permissions::NONE)), Some(SelfAssignableRoleBlock::AboveModeratorRoles));
        assert_eq!(block(role(6, 1, Permissions::NONE)), Some(SelfAssignableRoleBlock::ElevatedPermissions));
        assert_eq!(block(role(7, 1, Permissions::BYPASS_SLOWMODE)), Some(SelfAssignableRoleBlock::ElevatedPermissions));
    }

    #[test]
    fn picking() {
        let all = [Id(1), Id(2), Id(3)];
        let pick = |most, id, held: &[u64]| evaluate_self_assignable_role_pick(&all, most, Id(id), |id| held.contains(&id.0));
        assert_eq!(pick(Some(1), 1, &[2]), SelfAssignableRolePick::Allowed { replaced_role_ids: vec![Id(2)] });
        assert_eq!(pick(Some(2), 1, &[2, 3]), SelfAssignableRolePick::Refused { max_roles: 2 });
        assert_eq!(pick(None, 1, &[2, 3]), SelfAssignableRolePick::Allowed { replaced_role_ids: vec![] });
    }
}
