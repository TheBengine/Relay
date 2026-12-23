// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/RoleManagement.tsx

//! The roles of a member as they stand in a profile. The menu of a role only copies its id, which Relay does not offer.

use crate::menus::{use_guild_role_options, RoleCheckboxMenuItem};
use base::{tr, Id};
use css::{RoleManagement as styles, UserProfilePopout as profile_styles};
use icons::{PlusIcon, XIcon};
use shared::role_icon::RoleIcon;
use state::member::guild_member_commands;
use state::member::member_pending_edits::MemberEditField;
use state::permissions::permission_utils::{use_role_hierarchy, Role};
use state::theme::color_utils::{best_contrast_color, int2rgb};
use state::{guild_members, guilds, member_pending_edits, slots, GuildRole};
use std::rc::Rc;
use ui::action_menu::{MenuGroup, MenuItem};
use ui::commands::context_menu_commands;
use ui::commands::modal_commands::{self, modal};
use ui::dialogs::ConfirmModal;
use ui::{Tooltip, Trans};
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

fn roles_settings_path() -> Str {
    format!("{} > {}", tr!("Community settings"), tr!("Roles")).into()
}

/// What a right click on a role opens: a menu without anything in it.
pub fn open_role_context_menu(event: &MouseEvent) {
    context_menu_commands::open_from_event(event, |_| jsx! { <MenuGroup></MenuGroup> }, Default::default());
}

#[component]
fn RoleBadge(role: Rc<GuildRole>, can_remove: bool, guild_id: Id, user_id: Id) -> Node {
    let role_id = role.id;
    let label = tr!("Remove role {roleName}", roleName = &role.name);
    let indicator = jsx! {
        <span className={styles::roleIndicator} style={style! { "background-color" => int2rgb(role.color) }}
            data-flx="guild.role-management.role-badge.role-indicator" />
    };
    let mark = if can_remove {
        jsx! {
            <Tooltip text={&label}>
                <FocusRing offset={-2}>
                    <button type="button" className={styles::roleRemoveButton}
                        onClick={move || guild_member_commands::set_role(guild_id, user_id, role_id, false)} aria-label={label}
                        data-flx="guild.role-management.role-badge.role-remove-button.remove-role">
                        <XIcon weight="bold" className={cx![styles::roleRemoveIconContainer, profile_styles::roleRemoveIcon]}
                            style={style! { "color" => best_contrast_color(role.color) }}
                            data-flx="guild.role-management.role-badge.role-remove-icon-container" />
                        {indicator}
                    </button>
                </FocusRing>
            </Tooltip>
        }
    } else {
        jsx! {
            <div className={styles::roleRemoveButtonContainer} data-flx="guild.role-management.role-badge.role-remove-button-container">
                {indicator}
            </div>
        }
    };
    jsx! {
        <div className={cx![styles::roleBadge, profile_styles::role]} onContextMenu={|event: MouseEvent| open_role_context_menu(&event)}
            data-flx="guild.role-management.role-badge.role-badge.context-menu">
            {mark}
            <RoleIcon role={&role} size={16} decorative={true} />
            <div className={styles::roleName} data-flx="guild.role-management.role-badge.role-name">{&role.name}</div>
        </div>
    }
}

#[component]
pub fn RoleList(guild_id: Id, user_id: Id, roles: Vec<Rc<GuildRole>>, can_manage: bool) -> Node {
    let guild = guilds().get_guild(guild_id);
    let hierarchy = use_role_hierarchy(guild.as_ref());
    if roles.is_empty() && !can_manage {
        return Node::Empty;
    }
    let badges = roles.iter().map(|role| {
        let known = Role { id: role.id, position: role.position, permissions: role.permissions };
        let can_remove = can_manage && hierarchy.can_manage_role(known);
        jsx! { <RoleBadge key={role.id} role={role} canRemove={can_remove} guildId={guild_id} userId={user_id} /> }
    });
    jsx! {
        <div className={styles::roleListContainer} data-flx="guild.role-management.role-list.role-list-container">
            {badges.collect::<Vec<_>>()}
        </div>
    }
}

#[component]
fn ManageRolesMenuContent(guild_id: Id, user_id: Id, on_close: Callback) -> Node {
    let guild = guilds().get_guild(guild_id);
    let member = guild_members().get_member(guild_id, user_id);
    let options = use_guild_role_options(guild.as_ref());
    if options.is_empty() {
        let open_settings = move || {
            on_close.run();
            slots::OPEN_GUILD_SETTINGS.call((guild_id, Some("roles")));
        };
        return jsx! {
            <MenuGroup>
                <MenuItem onClick={open_settings}>
                    <Trans>{tr!("No roles yet. Add roles in {rolesSettingsPath}", rolesSettingsPath = roles_settings_path())}</Trans>
                </MenuItem>
            </MenuGroup>
        };
    }
    let items = options.into_iter().map(|(role, can_manage)| {
        let role_id = role.id;
        let confirmed = member.as_ref().is_some_and(|member| member.roles.contains(&role_id));
        let has_role = member_pending_edits().value(guild_id, user_id, MemberEditField::Role(role_id), confirmed);
        let toggle = move || {
            if can_manage {
                guild_member_commands::set_role(guild_id, user_id, role_id, !has_role);
            }
        };
        jsx! { <RoleCheckboxMenuItem key={role_id} role={role} checked={has_role} disabled={!can_manage} onToggle={toggle} /> }
    });
    jsx! { <MenuGroup>{items.collect::<Vec<_>>()}</MenuGroup> }
}

fn open_no_roles_modal(guild_id: Id) {
    let open_settings = move || {
        modal_commands::pop();
        slots::OPEN_GUILD_SETTINGS.call((guild_id, Some("roles")));
    };
    modal_commands::push(modal(move || {
        let description = jsx! {
            <>
                <Trans>"There are no roles to assign in this community at this time, but you can create a new role in "</Trans>
                <button type="button" className={styles::noRolesLink} onClick={open_settings}
                    data-flx="guild.role-management.no-roles-modal-description.no-roles-link.open-roles-settings.button">
                    <Trans>{roles_settings_path()}</Trans>
                </button>
                <Trans>"."</Trans>
            </>
        };
        jsx! { <ConfirmModal title={tr!("No roles available")} description={description} /> }
    }));
}

#[component]
pub fn AddRoleButton(guild_id: Id, user_id: Id) -> Node {
    let guild = guilds().get_guild(guild_id);
    let member = guild_members().get_member(guild_id, user_id);
    let has_roles = guild.as_ref().is_some_and(|guild| guild.roles.values().any(|role| !role.is_everyone()));
    if guild.is_none() || member.is_none() {
        return Node::Empty;
    }
    let click = move |event: MouseEvent| {
        if !has_roles {
            return open_no_roles_modal(guild_id);
        }
        let menu = move |on_close: Callback| jsx! { <ManageRolesMenuContent guildId={guild_id} userId={user_id} onClose={on_close} /> };
        context_menu_commands::open_from_event(&event, menu, Default::default());
    };
    jsx! {
        <Tooltip text={tr!("Add role")}>
            <FocusRing offset={-2}>
                <button type="button" className={cx![styles::assignRoleButton, styles::assignRoleButtonIcon]} onClick={click}
                    aria-label={tr!("Add role")} data-flx="guild.role-management.add-role-button.add-role-button.click">
                    <PlusIcon weight="bold" className={styles::iconSize} data-flx="guild.role-management.add-role-button.icon-size" />
                </button>
            </FocusRing>
        </Tooltip>
    }
}
