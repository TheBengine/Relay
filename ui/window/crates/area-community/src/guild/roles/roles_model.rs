// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/GuildRolesTab.tsx and guild_roles_tab/shared.ts

//! What is chosen and changed. The list at the side and the page both read it.

use super::role_move_operation::Movable;
use base::{Id, Permissions, Str};
use shared::permission_components::sort_roles_by_position;
use state::guild::guild_role::GuildRole;
use state::permissions::permission::On;
use state::permissions::permission_utils::compute_permissions;
use state::relay::relay_guild_admin::relay_is_builtin_role;
use state::{guild_members, guilds, permission, users, Guild, GuildMember};
use std::rc::Rc;
use view::prelude::*;

#[derive(Clone, PartialEq, Default, Debug)]
pub struct RoleUpdate {
    pub name: Option<Str>,
    pub color: Option<u32>,
    pub permissions: Option<Permissions>,
}

pub fn apply_role_update(role: &Rc<GuildRole>, update: Option<&RoleUpdate>) -> Rc<GuildRole> {
    let Some(update) = update else { return role.clone() };
    let mut changed = (**role).clone();
    changed.name = update.name.clone().unwrap_or(changed.name);
    changed.color = update.color.unwrap_or(changed.color);
    changed.permissions = update.permissions.unwrap_or(changed.permissions);
    Rc::new(changed)
}

#[derive(Clone, Copy, PartialEq)]
pub struct RolesModel {
    pub guild_id: Id,
    pub selected: State<Option<Id>>,
    pub updates: State<Vec<(Id, RoleUpdate)>>,
    /// Moved here and not saved.
    pub pending_order: State<Option<Vec<Id>>>,
    /// What a new role's order will be once the server has told it.
    pub optimistic_order: State<Option<Vec<Id>>>,
    /// A role was asked for; the next new one is chosen.
    pub creating: State<bool>,
}

/// The community as seen by whoever edits its roles.
pub struct RolesView {
    pub guild: Rc<Guild>,
    pub is_owner: bool,
    pub can_manage: bool,
    member: Option<Rc<GuildMember>>,
    /// The highest role of this person: its number and position.
    highest: Option<(Id, i32)>,
}

pub fn use_roles_model(guild_id: Id) -> RolesModel {
    RolesModel {
        guild_id,
        selected: use_state(|| None),
        updates: use_state(Vec::new),
        pending_order: use_state(|| None),
        optimistic_order: use_state(|| None),
        creating: use_state(|| false),
    }
}

impl RolesModel {
    pub fn view(&self) -> Option<RolesView> {
        let guild = guilds().get_guild(self.guild_id)?;
        let me = users().get_current_user()?;
        let member = guild_members().get_member(self.guild_id, me.id);
        let mut own: Vec<Rc<GuildRole>> =
            member.iter().flat_map(|member| member.roles.iter()).filter_map(|id| guild.roles.get(id).cloned()).collect();
        sort_roles_by_position(&mut own, |role| (role.id, role.position.into()));
        Some(RolesView {
            is_owner: guild.is_owner(Some(me.id)),
            can_manage: permission().can(Permissions::MANAGE_ROLES, On::Guild(self.guild_id)),
            highest: own.first().map(|role| (role.id, role.position)),
            member,
            guild,
        })
    }

    /// The highest first, as moved here.
    pub fn roles(&self, view: &RolesView) -> Vec<Rc<GuildRole>> {
        let sorted = view.sorted();
        let Some(order) = self.pending_order.get().or_else(|| self.optimistic_order.get()) else { return sorted };
        let known = order.iter().filter_map(|id| view.guild.roles.get(id).cloned());
        let missing = sorted.iter().filter(|role| !order.contains(&role.id)).cloned();
        known.chain(missing).collect()
    }

    pub fn with_updates(&self, role: &Rc<GuildRole>) -> Rc<GuildRole> {
        self.updates.with(|updates| apply_role_update(role, updates.iter().find(|(id, _)| *id == role.id).map(|(_, update)| update)))
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.updates.with(|updates| !updates.is_empty()) || self.pending_order.with(Option::is_some)
    }

    pub fn reset(&self) {
        self.updates.set(Vec::new());
        self.pending_order.set(None);
    }

    /// Notes a change; a role that is as it was saved is no longer changed.
    pub fn change(&self, role: Id, change: impl FnOnce(&mut RoleUpdate)) {
        let original = rx::untracked(|| guilds().get_guild(self.guild_id)).and_then(|guild| guild.roles.get(&role).cloned());
        self.updates.update(|updates| {
            let place = updates.iter().position(|(id, _)| *id == role).unwrap_or_else(|| {
                updates.push((role, RoleUpdate::default()));
                updates.len() - 1
            });
            change(&mut updates[place].1);
            if original.is_some_and(|original| *apply_role_update(&original, Some(&updates[place].1)) == *original) {
                updates.remove(place);
            }
        });
    }
}

impl RolesView {
    pub fn sorted(&self) -> Vec<Rc<GuildRole>> {
        let mut roles: Vec<_> = self.guild.roles.values().cloned().collect();
        sort_roles_by_position(&mut roles, |role| (role.id, role.position.into()));
        roles
    }

    /// Relay's own roles are fixed; else the order of roles decides.
    pub fn is_locked(&self, role: &GuildRole) -> bool {
        if relay_is_builtin_role(role.position.into(), role.is_everyone()) {
            return true;
        }
        if self.is_owner || role.is_everyone() {
            return false;
        }
        match self.highest.filter(|_| self.can_manage) {
            None => true,
            Some((id, position)) => position < role.position || (position == role.position && id >= role.id),
        }
    }

    pub fn movable(&self, role: &GuildRole) -> Movable {
        Movable { id: role.id, is_everyone: role.is_everyone(), is_locked: self.is_locked(role) }
    }

    pub fn own_permissions(&self) -> Permissions {
        let me = users().current_user_id().unwrap_or_default();
        base::perm::with_implicit_thread_bits(compute_permissions(me, &self.guild, None, None, true))
    }

    /// Would this person lose the permission if the role did?
    pub fn would_remove_own_permission(&self, wanted: Permissions, role_id: Id) -> bool {
        let Some(member) = self.member.as_ref().filter(|_| !self.is_owner) else { return false };
        let has_role = member.roles.contains(&role_id) || role_id == self.guild.id;
        if !has_role || !self.guild.roles.get(&role_id).is_some_and(|role| role.permissions.has(wanted)) {
            return false;
        }
        let others = member.roles.iter().filter(|id| **id != role_id).chain([&self.guild.id]);
        let left = others.filter_map(|id| self.guild.roles.get(id)).fold(Permissions(0), |left, role| left | role.permissions);
        !left.has(Permissions::ADMINISTRATOR) && !left.has(wanted)
    }
}
