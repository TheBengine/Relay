// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/permissions/utils/PermissionUtils.ts

mod specs;

#[allow(unused_imports)]
use crate::guild::pending::*;
use crate::channel::channel::Channel;
use crate::guild::guild::Guild;
use crate::guild::guild_role::GuildRole;
use base::constants::guild_constants::guild_mfa_level;
use base::perm::{compute, Inputs, Rank};
use base::wire::Overwrite;
use base::{Id, Permissions};
use std::rc::Rc;

pub use specs::*;

pub const NONE: Permissions = Permissions::NONE;

/// As much of a role as permissions need.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Role {
    pub id: Id,
    pub permissions: Permissions,
    pub position: i32,
}
impl Role {
    pub fn rank(&self) -> Rank {
        Rank { id: self.id, position: self.position.into() }
    }
}
impl From<&GuildRole> for Role {
    fn from(role: &GuildRole) -> Self {
        Self { id: role.id, permissions: role.permissions, position: role.position }
    }
}

/// What permissions are asked about.
#[derive(Clone, Copy)]
pub enum Context<'a> {
    Channel(&'a Channel),
    Guild(&'a Guild),
}
impl<'a> From<&'a Channel> for Context<'a> {
    fn from(channel: &'a Channel) -> Self {
        Self::Channel(channel)
    }
}
impl<'a> From<&'a Rc<Channel>> for Context<'a> {
    fn from(channel: &'a Rc<Channel>) -> Self {
        Self::Channel(channel)
    }
}
impl<'a> From<&'a Guild> for Context<'a> {
    fn from(guild: &'a Guild) -> Self {
        Self::Guild(guild)
    }
}
impl<'a> From<&'a Rc<Guild>> for Context<'a> {
    fn from(guild: &'a Rc<Guild>) -> Self {
        Self::Guild(guild)
    }
}

/// `overwrites` and `roles` go over those of the channel and the community: what an editor shows before it is saved.
pub fn compute_permissions<'a>(
    user: Id,
    context: impl Into<Context<'a>>,
    overwrites: Option<&[Overwrite]>,
    roles: Option<&[Role]>,
    check_elevated: bool,
) -> Permissions {
    let context = context.into();
    let known = match context {
        Context::Channel(channel) => channel.guild_id.and_then(|id| crate::guilds().get_guild(id)),
        Context::Guild(guild) => crate::guilds().get_guild(guild.id),
    };
    let (guild, own): (&Guild, &[Overwrite]) = match (context, &known) {
        (Context::Channel(channel), Some(guild)) => (guild, &channel.permission_overwrites),
        (Context::Channel(_), None) => return NONE,
        (Context::Guild(guild), _) => (guild, &[]),
    };
    // Of two rules for the same id the last one counts.
    let joined: Vec<Overwrite>;
    let overwrites = match overwrites {
        Some(more) if !more.is_empty() => {
            joined = own.iter().chain(more).cloned().collect();
            &joined
        }
        _ => own,
    };
    let role = |id: Id| {
        let changed = roles.and_then(|roles| roles.iter().rev().find(|role| role.id == id)).map(|role| role.permissions);
        changed.or_else(|| known.as_ref()?.roles.get(&id).map(|role| role.permissions))
    };
    let member = crate::guild_members().get_member(guild.id, user);
    let is_me = host::session::session().user_id() == Some(user);
    let lacks_second_factor = check_elevated && is_me && guild.mfa_level == guild_mfa_level::ELEVATED && {
        crate::users().get_current_user().is_some_and(|me| !me.mfa_enabled.or(false))
    };
    compute(&Inputs {
        user,
        guild: guild.id,
        owner: guild.owner_id,
        role: &role,
        member_roles: member.as_ref().map(|member| &member.roles[..]),
        overwrites,
        features: known.as_ref().map(|guild| guild.relay_features()).unwrap_or_default(),
        visiting: is_me && known.as_ref().is_some_and(|guild| guild.visiting),
        lacks_second_factor,
    })
}

pub fn is_role_higher(guild: &Guild, user_id: Id, a: Option<Role>, b: Option<Role>) -> bool {
    base::perm::is_role_higher(guild.owner_id == user_id, a.map(|role| role.rank()), b.map(|role| role.rank()))
}

pub fn get_highest_role(guild: &Guild, user_id: Id) -> Option<Role> {
    let member = crate::guild_members().get_member(guild.id, user_id)?;
    let record = crate::guilds().get_guild(guild.id)?;
    highest_role(&record, &member.roles)
}

fn highest_role(guild: &Guild, held: &[Id]) -> Option<Role> {
    let roles = guild.roles.values().filter(|role| held.contains(&role.id)).map(|role| Role::from(&**role));
    roles.reduce(|best, next| if next.rank().is_above(best.rank()) { next } else { best })
}

pub fn can_manage_target_user(guild: &Guild, user_id: Id, user_highest_role: Option<Role>, target_user_id: Id) -> bool {
    if guild.owner_id == user_id {
        return true;
    }
    if !crate::guild_members().is_membership_known(guild.id, target_user_id) {
        return false;
    }
    is_role_higher(guild, user_id, user_highest_role, get_highest_role(guild, target_user_id))
}

pub fn can<'a>(
    permission: Permissions,
    user: Id,
    context: impl Into<Context<'a>>,
    overwrites: Option<&[Overwrite]>,
    roles: Option<&[Role]>,
) -> bool {
    compute_permissions(user, context, overwrites, roles, true).has(permission)
}

/// From `useRoleHierarchy`: what the present user may do with a community's roles and people. Make it anew at each
/// drawing, it reads the stores.
#[derive(Clone)]
pub struct RoleHierarchy {
    guild: Option<Rc<Guild>>,
    me: Option<Id>,
    pub current_user_highest_role: Option<Role>,
}

pub fn use_role_hierarchy(guild: Option<&Rc<Guild>>) -> RoleHierarchy {
    let me = crate::users().current_user().map(|me| me.id);
    let highest = guild.zip(me).and_then(|(guild, me)| get_highest_role(guild, me));
    RoleHierarchy { guild: guild.cloned(), me, current_user_highest_role: highest }
}

impl RoleHierarchy {
    pub fn can_manage_role(&self, role: Role) -> bool {
        let (Some(guild), Some(me)) = (&self.guild, self.me) else { return false };
        guild.owner_id == me
            || self.current_user_highest_role.is_some() && is_role_higher(guild, me, self.current_user_highest_role, Some(role))
    }

    pub fn can_manage_target(&self, target_user_id: Id) -> bool {
        let (Some(guild), Some(me)) = (&self.guild, self.me) else { return false };
        guild.owner_id == me
            || guild.owner_id != target_user_id
                && can_manage_target_user(guild, me, self.current_user_highest_role, target_user_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_highest_role_is_the_older_of_two_at_one_height() {
        let guild: base::wire::Guild = serde_json::from_str(
            r#"{"id":"1","owner_id":"2","roles":[{"id":"1"},{"id":"9","position":3},{"id":"8","position":3},{"id":"7","position":1}]}"#,
        )
        .unwrap();
        let guild = Guild::new(&guild);
        assert_eq!(highest_role(&guild, &[Id(7), Id(9), Id(8)]).map(|role| role.id), Some(Id(8)));
        assert_eq!(highest_role(&guild, &[]), None);
    }
}
