// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/modals/channel_tabs/ChannelPermissionsTab.tsx

//! What is chosen and changed. The list at the side and the page both read it.

use base::constants::thread_permission_utils::THREAD_PERMISSIONS;
use base::perm::with_implicit_thread_bits;
use base::wire::Overwrite;
use base::{texts, tr, Id, Permissions, Str};
use shared::permission_components::PermissionState;
use state::channel::channel_commands;
use state::permissions::permission::On;
use state::permissions::permission_utils::{compute_permissions, format_permission_label};
use state::user::nickname_utils::get_display_name;
use state::{channels, guild_members, guilds, permission, thread_guilds, users, Channel, Guild};
use std::rc::Rc;
use ui::commands::toast_commands;
use ui::dialogs::alerts::show_generic_error_modal;
use view::prelude::*;

pub const ROLE: u32 = 0;
pub const MEMBER: u32 = 1;
const NONE: Permissions = Permissions::NONE;

#[derive(Clone, Copy, PartialEq)]
pub struct ChannelPermissionsModel {
    pub channel_id: Id,
    pub selected: State<Option<Id>>,
    pub updates: State<Vec<Overwrite>>,
    deleted: State<Vec<Id>>,
    added: State<Vec<Id>>,
}

/// The channel as seen by whoever edits its rules.
pub struct PermissionsView {
    pub channel: Rc<Channel>,
    pub guild: Rc<Guild>,
    pub can_manage_channels: bool,
    pub can_manage_roles: bool,
    me: Id,
}

pub fn use_channel_permissions_model(channel_id: Id) -> ChannelPermissionsModel {
    ChannelPermissionsModel {
        channel_id,
        selected: use_state(|| None),
        updates: use_state(Vec::new),
        deleted: use_state(Vec::new),
        added: use_state(Vec::new),
    }
}

/// Roles as they rank, then members, then everyone.
fn in_order(mut rules: Vec<Overwrite>, everyone: Id, position: impl Fn(Id) -> Option<i32>) -> Vec<Overwrite> {
    rules.sort_by_key(|rule| {
        let is_member = rule.r#type != ROLE;
        let rank = if is_member { 0 } else { -i64::from(position(rule.id).unwrap_or(i32::MIN)) };
        (rule.id == everyone, is_member, rank, rule.id)
    });
    rules
}

pub fn apply_permission_state(rule: Overwrite, permissions: &[Permissions], state: PermissionState) -> Overwrite {
    permissions.iter().fold(rule, |mut rule, permission| {
        rule.allow = rule.allow - *permission;
        rule.deny = rule.deny - *permission;
        match state {
            PermissionState::Allow => rule.allow = rule.allow | *permission,
            PermissionState::Deny => rule.deny = rule.deny | *permission,
            PermissionState::Neutral => {}
        }
        rule
    })
}

fn same_rules(own: &[Overwrite], parent: &[Overwrite]) -> bool {
    own.len() == parent.len() && own.iter().all(|rule| parent.contains(rule))
}

impl ChannelPermissionsModel {
    pub fn view(&self) -> Option<PermissionsView> {
        let channel = channels().get_channel(self.channel_id)?;
        let guild = guilds().get_guild(channel.guild_id?)?;
        let may = |wanted| permission().can(wanted, On::Guild(guild.id));
        Some(PermissionsView {
            can_manage_channels: may(Permissions::MANAGE_CHANNELS),
            can_manage_roles: may(Permissions::MANAGE_ROLES),
            me: users().get_current_user()?.id,
            channel,
            guild,
        })
    }

    /// With what was changed here.
    pub fn rules(&self, view: &PermissionsView) -> Vec<Overwrite> {
        let (updates, deleted, added) = (self.updates.get(), self.deleted.get(), self.added.get());
        let everyone = view.guild.id;
        let mut rules: Vec<Overwrite> =
            view.channel.permission_overwrites.iter().filter(|rule| rule.id == everyone || !deleted.contains(&rule.id)).copied().collect();
        for id in added {
            if !rules.iter().any(|rule| rule.id == id) {
                rules.extend(updates.iter().find(|rule| rule.id == id));
            }
        }
        if !rules.iter().any(|rule| rule.id == everyone) {
            rules.push(Overwrite { id: everyone, r#type: ROLE, allow: NONE, deny: NONE });
        }
        for rule in &mut rules {
            *rule = updates.iter().find(|update| update.id == rule.id).copied().unwrap_or(*rule);
        }
        in_order(rules, everyone, |id| view.guild.roles.get(&id).map(|role| role.position))
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.updates.with(|updates| !updates.is_empty()) || self.deleted.with(|ids| !ids.is_empty()) || self.added.with(|ids| !ids.is_empty())
    }

    fn forget_changes(&self) {
        self.updates.set(Vec::new());
        self.deleted.set(Vec::new());
        self.added.set(Vec::new());
    }

    pub fn reset(&self) {
        self.forget_changes();
        if let Some(view) = rx::untracked(|| self.view()) {
            self.selected.set(Some(view.guild.id));
        }
    }

    /// Notes a changed rule; one that is as it was saved is no longer changed.
    pub fn change(&self, rule: Overwrite) {
        let Some(view) = rx::untracked(|| self.view()) else { return };
        let saved = view.channel.permission_overwrites.iter().find(|saved| saved.id == rule.id);
        let is_changed = match saved {
            _ if rx::untracked(|| self.added.with(|added| added.contains(&rule.id))) => true,
            Some(saved) => saved.allow != rule.allow || saved.deny != rule.deny,
            None => rule.allow != NONE || rule.deny != NONE,
        };
        self.updates.update(|updates| {
            updates.retain(|update| update.id != rule.id);
            if is_changed {
                updates.push(rule);
            }
        });
    }

    pub fn add(&self, id: Id, kind: u32) {
        self.added.update(|added| if !added.contains(&id) { added.push(id) });
        self.updates.update(|updates| {
            updates.retain(|update| update.id != id);
            updates.push(Overwrite { id, r#type: kind, allow: NONE, deny: NONE });
        });
        self.selected.set(Some(id));
    }

    pub fn remove(&self, id: Id) {
        let Some(view) = rx::untracked(|| self.view()).filter(|view| view.guild.id != id) else { return };
        let mut rules = rx::untracked(|| self.rules(&view));
        let place = rules.iter().position(|rule| rule.id == id).unwrap_or(0);
        rules.retain(|rule| rule.id != id);
        if rx::untracked(|| self.added.with(|added| added.contains(&id))) {
            self.added.update(|added| added.retain(|added| *added != id));
        } else {
            self.deleted.update(|deleted| if !deleted.contains(&id) { deleted.push(id) });
        }
        self.updates.update(|updates| updates.retain(|update| update.id != id));
        if rx::untracked(|| self.selected.get()) == Some(id) {
            self.selected.set(rules.get(place).or(rules.first()).map(|rule| rule.id));
        }
    }

    fn send(self, rules: Vec<Overwrite>, done: Str) {
        view::spawn(async move {
            match channel_commands::update_permission_overwrites(self.channel_id, &rules).await {
                Ok(_) => {
                    self.forget_changes();
                    toast_commands::brief_success(done);
                }
                Err(_) => show_generic_error_modal(Some(tr!("Couldn't update channel permissions")), texts::TRY_AGAIN_IN_A_MOMENT),
            }
        });
    }

    pub fn save(self) {
        let Some(view) = rx::untracked(|| self.view()).filter(PermissionsView::can_manage) else { return };
        let retired = if rx::untracked(|| thread_guilds().is_active(view.guild.id)) { NONE } else { Permissions(THREAD_PERMISSIONS) };
        let mut rules = rx::untracked(|| self.rules(&view));
        rules.retain(|rule| rule.id != view.guild.id || rule.allow != NONE || rule.deny != NONE);
        for rule in &mut rules {
            (rule.allow, rule.deny) = (rule.allow - retired, rule.deny - retired);
        }
        self.send(rules, tr!("Channel access updated"));
    }

    pub fn sync_with_parent(self) {
        let Some(view) = rx::untracked(|| self.view()).filter(PermissionsView::can_manage) else { return };
        if let Some(parent) = rx::untracked(|| view.parent()) {
            self.send(parent.permission_overwrites.to_vec(), tr!("Channel synced with parent category"));
        }
    }
}

impl PermissionsView {
    pub fn can_manage(&self) -> bool {
        self.can_manage_channels && self.can_manage_roles
    }

    /// The category that the rules may follow.
    pub fn parent(&self) -> Option<Rc<Channel>> {
        channels().get_channel(self.channel.parent_id?).filter(|parent| parent.is_guild_category())
    }

    pub fn is_synced_with(&self, parent: &Channel) -> bool {
        same_rules(&self.channel.permission_overwrites, &parent.permission_overwrites)
    }

    fn is_owner(&self) -> bool {
        self.guild.is_owner(Some(self.me))
    }

    /// What this person may do in the channel.
    fn own_permissions(&self) -> Permissions {
        with_implicit_thread_bits(compute_permissions(self.me, &*self.channel, None, None, true))
    }

    pub fn may_grant(&self, wanted: Permissions) -> bool {
        self.is_owner() || self.own_permissions().has(wanted)
    }

    fn would_remove_own_permission(&self, wanted: Permissions, rule: &Overwrite) -> bool {
        let Some(member) = guild_members().get_member(self.guild.id, self.me).filter(|_| !self.is_owner()) else { return false };
        let is_own = match rule.r#type {
            ROLE => rule.id == self.guild.id || member.roles.contains(&rule.id),
            _ => rule.id == self.me,
        };
        let mut rules = self.channel.permission_overwrites.to_vec();
        let Some(saved) = rules.iter_mut().find(|saved| saved.id == rule.id && saved.allow.has(wanted)).filter(|_| is_own) else {
            return false;
        };
        saved.allow = saved.allow - wanted;
        !compute_permissions(self.me, &*self.channel, Some(&rules), None, true).has(wanted)
    }

    pub fn warning(&self, wanted: Permissions, rule: &Overwrite) -> Option<Str> {
        self.would_remove_own_permission(wanted, rule).then(|| tr!("You can't remove this permission because it would remove it from you."))
    }

    /// Why the buttons of this permission are off limits.
    pub fn disabled_reason(&self, wanted: Permissions, rule: &Overwrite) -> Option<Str> {
        let missing = [(self.can_manage_channels, Permissions::MANAGE_CHANNELS), (self.can_manage_roles, Permissions::MANAGE_ROLES)];
        if let Some((_, missing)) = missing.into_iter().find(|(has, _)| !has) {
            let label = format_permission_label(missing, false);
            return Some(tr!("You need the \"{label}\" permission to edit these permissions.", label = label));
        }
        if !self.may_grant(wanted) {
            return Some(tr!("You can't grant a permission you don't have in this channel."));
        }
        self.warning(wanted, rule)
    }

    pub fn name_of(&self, rule: &Overwrite) -> Str {
        if rule.id == self.guild.id {
            return "@everyone".into();
        }
        if rule.r#type == ROLE {
            let role = self.guild.roles.get(&rule.id).map(|role| role.name.clone());
            return role.filter(|name| !name.is_empty()).unwrap_or_else(|| tr!("Unknown role"));
        }
        users().get_user(rule.id).map_or_else(|| tr!("Unknown user"), |user| get_display_name(&user))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(id: u64, kind: u32) -> Overwrite {
        Overwrite { id: Id(id), r#type: kind, allow: NONE, deny: NONE }
    }

    #[test]
    fn roles_come_first_and_everyone_last() {
        let rules = vec![rule(1, ROLE), rule(9, MEMBER), rule(3, ROLE), rule(8, MEMBER), rule(4, ROLE)];
        let sorted = in_order(rules, Id(1), |id| Some(if id == Id(4) { 7 } else { 2 }));
        assert_eq!(sorted.iter().map(|rule| rule.id.0).collect::<Vec<_>>(), [4, 3, 8, 9, 1]);
    }

    #[test]
    fn a_permission_is_allowed_or_denied_never_both() {
        let both = [Permissions::VIEW_CHANNEL, Permissions::SEND_MESSAGES];
        let allowed = apply_permission_state(rule(1, ROLE), &both, PermissionState::Allow);
        let denied = apply_permission_state(allowed, &both[..1], PermissionState::Deny);
        assert_eq!((denied.allow, denied.deny), (Permissions::SEND_MESSAGES, Permissions::VIEW_CHANNEL));
        let neutral = apply_permission_state(denied, &both, PermissionState::Neutral);
        assert_eq!((neutral.allow, neutral.deny), (NONE, NONE));
    }

    #[test]
    fn synced_means_the_same_rules_in_any_order() {
        assert!(same_rules(&[rule(1, ROLE), rule(2, MEMBER)], &[rule(2, MEMBER), rule(1, ROLE)]));
        assert!(!same_rules(&[rule(1, ROLE)], &[rule(1, MEMBER)]));
        assert!(!same_rules(&[rule(1, ROLE)], &[]));
    }
}
