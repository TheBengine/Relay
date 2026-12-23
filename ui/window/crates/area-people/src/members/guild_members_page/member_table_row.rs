// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/guild_members_page/MemberTableRow.tsx

use super::roles_filter_menu_content::role_dot_color;
use super::search_api::MemberDisplayData;
use crate::members::awaiting::open_role_context_menu;
use base::{tr, Id};
use css::GuildMembersPage as styles;
use icons::{CrownIcon, DotsThreeVerticalIcon};
use shared::avatar::StatusAwareAvatar;
use state::input::keyboard_utils::is_keyboard_activation_key;
use state::theme::color_utils::int2rgb;
use state::user::{avatar_utils, nickname_utils};
use state::{guild_members, guilds, users, GuildRole};
use std::rc::Rc;
use ui::action_menu::{MenuGroup, MenuItemPrimitive};
use ui::commands::context_menu_commands;
use ui::components::BaseAvatar;
use ui_base::theme::rem_from_px;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// Every role of somebody who has more than fit in the row; only to read.
fn overflow_roles_menu(roles: &[Rc<GuildRole>]) -> Node {
    let items = roles.iter().map(|role| jsx! {
        <MenuItemPrimitive key={role.id} label={&role.name} closeOnSelect={false}>
            <div className={styles::readonlyRoleItem} onContextMenu={|event: MouseEvent| open_role_context_menu(&event)}
                data-flx="channel.guild-members-page.handle-overflow-roles-click.readonly-role-item.open-role-context-menu">
                <div className={styles::readonlyRoleLabel} data-flx="channel.guild-members-page.handle-overflow-roles-click.readonly-role-label">
                    <span className={styles::readonlyRoleDot} style={style! { "background-color" => role_dot_color(role) }}
                        data-flx="channel.guild-members-page.handle-overflow-roles-click.readonly-role-dot" />
                    <span data-flx="channel.guild-members-page.handle-overflow-roles-click.span">{&role.name}</span>
                </div>
                <div className={styles::readonlyRoleSpacer} data-flx="channel.guild-members-page.handle-overflow-roles-click.readonly-role-spacer" />
            </div>
        </MenuItemPrimitive>
    });
    jsx! { <MenuGroup>{items.collect::<Vec<_>>()}</MenuGroup> }
}

#[component]
pub fn MemberTableRow(
    data: MemberDisplayData,
    guild_id: Id,
    is_owner: bool,
    active_menu_member_id: Option<Id>,
    context_menu_member_id: Option<Id>,
    on_actions_click: Callback<(Id, MouseEvent)>,
    on_context_menu: Callback<(Id, MouseEvent)>,
    on_row_click: Callback<Id>,
) -> Node {
    let id = data.user_id;
    let is_actions_menu_active = active_menu_member_id == Some(id);
    let is_context_menu_active = context_menu_member_id == Some(id);
    let user = users().get_user(id);
    let member = guild_members().get_member(guild_id, id);
    let role_color = member.as_ref().and_then(|member| member.color_string());
    let role_ids = member.as_ref().map_or(&data.role_ids, |member| &member.roles);
    let roles = guilds().get_guild_roles(guild_id, false);
    let mut member_roles: Vec<Rc<GuildRole>> =
        role_ids.iter().filter_map(|id| roles.iter().find(|role| role.id == *id).cloned()).collect();
    member_roles.sort_by_key(|role| std::cmp::Reverse(role.position));
    let extra_roles_count = member_roles.len().saturating_sub(1);
    let top_role = member_roles.first().cloned();
    let nick = member.as_ref().and_then(|member| member.nick.as_ref()).into_iter().chain(&data.nickname).chain([&data.display_name]);
    let nick = nick.into_iter().find(|name| !name.is_empty()).cloned().unwrap_or_default();
    let display_name = nickname_utils::format_nickname_for_streamer_mode(&nick);
    let tag = user.as_ref().map_or_else(|| data.tag.clone(), |user| user.tag());
    let row_click = on_row_click.clone();
    let handle_row_key_down = move |event: KeyboardEvent| {
        let on_row = event.target().as_ref() == Some(event.current_target().as_ref());
        if on_row && is_keyboard_activation_key(&event.key()) {
            event.prevent_default();
            on_row_click.call(id);
        }
    };
    let avatar = match &user {
        Some(user) => jsx! { <><StatusAwareAvatar user={Some(user.clone())} size={32} guildId={guild_id} disablePresence={true} /></> },
        None => jsx! {
            <><BaseAvatar size={32.0} avatarUrl={avatar_utils::get_user_avatar_url(id, None, false, None)} userTag={&tag}
                data-flx="channel.guild-members-page.member-table-row.base-avatar" /></>
        },
    };
    let top_role = top_role.map(|role| {
        let background = if role.color == 0 {
            "var(--background-secondary)".to_owned()
        } else {
            format!("color-mix(in srgb, {} 20%, var(--background-secondary-alt))", int2rgb(role.color))
        };
        jsx! {
            <span className={styles::rolePill} style={style! { "background-color" => background }}
                onContextMenu={|event: MouseEvent| open_role_context_menu(&event)}
                data-flx="channel.guild-members-page.member-table-row.role-pill.top-role-context-menu">
                <span className={styles::roleDot} style={style! { "background-color" => role_dot_color(&role) }}
                    data-flx="channel.guild-members-page.member-table-row.role-dot" />
                {&role.name}
            </span>
        }
    });
    let handle_overflow_roles_click = move |event: MouseEvent| {
        event.stop_propagation();
        let menu = with!((member_roles) move || overflow_roles_menu(&member_roles));
        context_menu_commands::open_from_element_bottom_right(&event, menu, Default::default());
    };
    jsx! {
        <div
            className={styles::row}
            role="row"
            data-menu-active={(is_context_menu_active || is_actions_menu_active).then_some("")}
            onContextMenu={move |event: MouseEvent| {
                event.prevent_default();
                on_context_menu.call((id, event));
            }}
            onClick={move || row_click.call(id)}
            onKeyDown={handle_row_key_down}
            tabIndex={0}
            aria-label={tr!("View member profile for {displayName}", displayName = &display_name)}
            data-flx="channel.guild-members-page.member-table-row.row"
        >
            <div className={cx![styles::cell, styles::nameColumn]} role="cell" data-flx="channel.guild-members-page.member-table-row.cell">
                <div className={styles::nameCell} data-flx="channel.guild-members-page.member-table-row.name-cell">
                    {avatar}
                    <div className={styles::nameInfo} data-flx="channel.guild-members-page.member-table-row.name-info">
                        <div className={styles::nameRow} data-flx="channel.guild-members-page.member-table-row.name-row">
                            <span className={styles::displayName} style={role_color.map(|color| style! { "color" => color })}
                                data-flx="channel.guild-members-page.member-table-row.display-name">
                                {&display_name}
                            </span>
                            {is_owner.then(|| jsx! {
                                <Tooltip text={tr!("Community owner")}>
                                    <CrownIcon className={styles::ownerIcon} weight="fill"
                                        data-flx="channel.guild-members-page.member-table-row.owner-icon" />
                                </Tooltip>
                            })}
                        </div>
                        <span className={styles::tag} data-flx="channel.guild-members-page.member-table-row.tag">{&tag}</span>
                    </div>
                </div>
            </div>
            <div className={cx![styles::cell, styles::rolesColumn]} role="cell" data-flx="channel.guild-members-page.member-table-row.cell--5">
                <div className={styles::rolesCell} data-flx="channel.guild-members-page.member-table-row.roles-cell">
                    {top_role}
                    {(extra_roles_count > 0).then(|| jsx! {
                        <Tooltip text={tr!("View all roles")}>
                            <button type="button" className={styles::overflowPill} onClick={handle_overflow_roles_click}
                                aria-label={tr!("View all roles for {displayName}", displayName = &display_name)} aria-haspopup="menu"
                                data-flx="channel.guild-members-page.member-table-row.overflow-pill.overflow-roles-click.button">
                                "+" {extra_roles_count}
                            </button>
                        </Tooltip>
                    })}
                </div>
            </div>
            <div className={cx![styles::cell, styles::actionsColumn]} role="cell" data-flx="channel.guild-members-page.member-table-row.cell--6">
                <button
                    type="button"
                    className={styles::actionsButton}
                    data-menu-active={is_actions_menu_active.then_some("")}
                    onClick={move |event: MouseEvent| {
                        event.stop_propagation();
                        on_actions_click.call((id, event));
                    }}
                    aria-label={tr!("Member actions for {displayName}", displayName = &display_name)}
                    aria-haspopup="menu"
                    data-flx="channel.guild-members-page.member-table-row.actions-button.actions-click"
                >
                    <DotsThreeVerticalIcon weight="bold" size={rem_from_px(18)}
                        data-flx="channel.guild-members-page.member-table-row.dots-three-vertical-icon" />
                </button>
            </div>
        </div>
    }
}
