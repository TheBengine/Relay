// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/GuildMemberMenuItems.tsx, user/components/modals/ChangeNicknameModal.tsx
// and threads/components/RemoveFromThreadMenuItem.tsx

use super::role_menu_items::*;
use base::perm::Permissions;
use base::wire::{self, Field};
use base::{tr, Id};
use css::MenuItems as styles;
use shared::base_change_nickname_modal::{BaseChangeNicknameModal, Saving};
use state::member::guild_member_commands::{self, GuildProfilePatch, MemberUpdateParams};
use state::member::member_pending_edits::MemberEditField;
use state::permissions::permission::On;
use state::threads::thread_action_rules::can_remove_thread_members;
use state::threads::thread_commands;
use state::{channels, guild_members, guilds, member_pending_edits, permission, thread_guilds, thread_roster, users};
use state::{Channel, GuildMember, User};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::{ChangeNicknameIcon, KickMemberIcon};
use ui::action_menu::{MenuGroup, MenuItem, SubMenu};
use ui::commands::modal_commands::{self, modal};
use ui::commands::toast_commands;
use view::prelude::*;

/// Whether they have a role, or will have once the server has answered.
pub fn holds_role(guild_id: Id, user_id: Id, role_id: Id) -> bool {
    let has = guild_members().get_member(guild_id, user_id).is_some_and(|member| member.has_role(role_id));
    member_pending_edits().value(guild_id, user_id, MemberEditField::Role(role_id), has)
}

#[component]
pub fn ManageRolesMenuItem(guild_id: Id, user_id: Id) -> Node {
    let guild = guilds().get_guild(guild_id);
    let can_manage_roles = permission().can(Permissions::MANAGE_ROLES, On::Guild(guild_id));
    let member = guild_members().get_member(guild_id, user_id);
    let mut visible = use_guild_role_options(guild.as_ref());
    if !can_manage_roles {
        visible.retain(|(role, _)| member.as_ref().is_some_and(|member| member.has_role(role.id)));
    }
    if visible.is_empty() {
        return Node::Empty;
    }
    let list = move |()| {
        let items = visible.iter().map(|(role, can_manage)| {
            let role_id = role.id;
            if !can_manage_roles {
                return jsx! {
                    <MenuItem key={role_id} closeOnSelect={false}>
                        <div role="group" className={styles::readonlyRoleItem}
                            data-flx="ui.action-menu.items.guild-member-menu-items.manage-roles-menu-item.group.open-role-context-menu--2">
                            <RoleMenuItemLabel role={role} flx="ui.action-menu.items.guild-member-menu-items.manage-roles-menu-item.div--2" />
                            <div className={styles::readonlyRoleSpacer}
                                data-flx="ui.action-menu.items.guild-member-menu-items.manage-roles-menu-item.div--4" />
                        </div>
                    </MenuItem>
                };
            }
            let has_role = holds_role(guild_id, user_id, role_id);
            jsx! {
                <RoleCheckboxMenuItem key={role_id} role={role} checked={has_role} disabled={!can_manage}
                    onToggle={move || guild_member_commands::set_role(guild_id, user_id, role_id, !has_role)} />
            }
        });
        jsx! { <MenuGroup>{items.collect::<Vec<_>>()}</MenuGroup> }
    };
    jsx! { <SubMenu label={tr!("Roles")} render={list} /> }
}

#[component]
pub fn ChangeNicknameModal(guild_id: Id, user: Rc<User>, member: Rc<GuildMember>) -> Node {
    let user_id = user.id;
    let is_current_user = users().current_user_id() == Some(user_id);
    let save = move |nick: Option<Str>| -> Saving {
        let nick = nick.map_or(Field::Null, Field::Is);
        Box::pin(async move {
            if is_current_user {
                guild_member_commands::update_profile(guild_id, GuildProfilePatch { nick, ..Default::default() }).await?;
            } else {
                let member = wire::Member { nick, ..Default::default() };
                guild_member_commands::update(guild_id, user_id, MemberUpdateParams { member, ..Default::default() }).await?;
            }
            Ok(())
        })
    };
    jsx! { <BaseChangeNicknameModal currentNick={member.nick.clone().unwrap_or_default()} displayName={user.display_name()} onSave={save} /> }
}

/// Only for those who may: the menu asks before (`canManageNicknames`).
#[component]
pub fn ChangeNicknameMenuItem(guild_id: Id, user: Rc<User>, member: Rc<GuildMember>, on_close: Callback) -> Node {
    let icon = jsx! { <ChangeNicknameIcon size={16} data-flx="ui.action-menu.items.guild-member-menu-items.change-nickname-menu-item.change-nickname-icon" /> };
    let change = move || {
        on_close.run();
        modal_commands::push(modal(with!((user, member) move || jsx! {
            <ChangeNicknameModal guildId={guild_id} user={&user} member={&member} />
        })));
    };
    jsx! { <MenuItem icon={icon} onClick={change}>{tr!("Change nickname")}</MenuItem> }
}

/// The thread they can be taken out of from here.
pub fn get_removable_thread(guild_id: Id, channel_id: Option<Id>, user_id: Id) -> Option<Rc<Channel>> {
    if !thread_guilds().is_active(guild_id) || users().current_user_id() == Some(user_id) {
        return None;
    }
    let thread = channels().get_channel(channel_id?).filter(|channel| channel.is_thread())?;
    let is_member = thread_roster().get_members(thread.id)?.iter().any(|member| member.user_id == user_id);
    (is_member && can_remove_thread_members(&thread)).then_some(thread)
}

#[component]
pub fn RemoveFromThreadMenuItem(thread: Rc<Channel>, user_id: Id, on_close: Callback) -> Node {
    let icon = jsx! { <KickMemberIcon size={16} data-flx="threads.remove-from-thread-menu-item.icon" /> };
    let remove = move || {
        on_close.run();
        view::spawn(with!((thread) async move {
            if let Err(error) = thread_commands::remove_thread_member(&thread, user_id).await {
                toast_commands::error(tr!("Something went wrong: {detail}", detail = error.text()));
            }
        }));
    };
    jsx! { <MenuItem icon={icon} onClick={remove} danger={true}>{tr!("Remove from thread")}</MenuItem> }
}
