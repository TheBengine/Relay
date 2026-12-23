// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MemberListItem.tsx

use super::awaiting::{is_member_list_typing, member_popout, with_tooltip};
use super::compact_member_custom_status::CompactMemberCustomStatus;
use super::use_member_list_presence::{use_member_list_custom_status, use_member_list_mobile, use_member_list_presence};
use base::constants::guild_constants::guild_features;
use base::{tr, Id};
use css::MemberListItem as styles;
use icons::CrownIcon;
use shared::avatar::StatusAwareAvatar;
use ui_base::hooks::{use_text_overflow, TextOverflow};
use shared::user_tag::UserTag;
use state::presence::presence::is_offline_status;
use state::slots::{self, MemberPopout, MemberShown, MenuFor};
use state::user::{avatar_utils, nickname_utils};
use state::{guilds, users, GuildMember, User};
use std::rc::Rc;
use ui::commands::context_menu_commands;
use ui::components::focus_ring_wrapper::FocusRingWrapper;
use ui::state::context_menu::ContextMenuConfig;
use ui::utils::status_types::status_type_label;
use ui_base::tooltip::Tooltip;
use ui_base::utils::app_zoom::app_rem_scale;
use view::prelude::*;

const MEMBER_AVATAR_SIZE: u32 = 32;

/// `status`: known already, otherwise the list's own.
#[component]
pub fn MemberListItem(
    user: Rc<User>,
    channel_id: Id,
    guild_id: Option<Id>,
    guild_member: Option<Rc<GuildMember>>,
    status: Option<Str>,
    is_owner: bool,
    role_color: Option<Str>,
    display_name: Option<Str>,
) -> Node {
    let id = user.id;
    let is_current_user = users().current_user_id() == Some(id);
    let own_status = use_member_list_presence(guild_id, channel_id, id, status.is_none());
    let status = status.unwrap_or(own_status);
    let custom_status = use_member_list_custom_status(guild_id, channel_id, id);
    let is_mobile = use_member_list_mobile(guild_id, channel_id, id, !is_current_user);
    let is_mobile = is_mobile.filter(|_| !is_current_user);
    let context_menu_open = use_state(|| false);
    let context_menu_ticket = use_ref(|| 0u32);
    let is_typing = is_member_list_typing(channel_id, id);
    let handle_context_menu = with!((user, guild_member) move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let ticket = context_menu_ticket.get() + 1;
        context_menu_ticket.set(ticket);
        context_menu_open.set(true);
        let menu = with!((user, guild_member) move |on_close: Callback| match guild_id {
            Some(guild) => slots::GUILD_MEMBER_CONTEXT_MENU.call(MenuFor {
                about: MemberShown { user: user.clone(), guild, channel: Some(channel_id), member: guild_member.clone() },
                on_close,
            }),
            None => slots::GROUP_DM_MEMBER_CONTEXT_MENU.call(MenuFor { about: (id, channel_id), on_close }),
        });
        let on_close = Callback::new(move |()| {
            if context_menu_ticket.get() == ticket {
                context_menu_open.set(false);
            }
        });
        let config = ContextMenuConfig { on_close: Some(on_close), ..Default::default() };
        context_menu_commands::open_from_event(&event, menu, config);
    });
    let hides_crown = || {
        let guild = guild_id.and_then(|guild| guilds().get_guild(guild));
        guild.is_some_and(|guild| guild.has_feature(guild_features::HIDE_OWNER_CROWN))
    };
    let show_owner_crown = is_owner && !hides_crown();
    let nickname = display_name
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| nickname_utils::get_nickname(&user, guild_id, Some(channel_id)));
    let name_ref = use_ref(|| None::<HtmlElement>);
    let is_name_overflowing = use_text_overflow(name_ref, Some(&nickname), TextOverflow { measure_text_range: true, ..Default::default() });
    let avatar_url = |animated: bool| {
        let (guild, member) = (guild_id?, guild_member.as_ref()?);
        Some(Some(avatar_utils::get_guild_member_display_avatar_url(
            guild,
            id,
            user.avatar.as_deref(),
            member.avatar.as_deref(),
            member.is_avatar_unset(),
            animated,
            Some(f64::from(MEMBER_AVATAR_SIZE) * app_rem_scale()),
        )))
    };
    let role_color = role_color.filter(|color| !color.is_empty());
    let name_content = jsx! {
        <span
            ref={name_ref}
            className={cx![styles::name, (role_color.is_some(), styles::nameRoleColored)]}
            style={role_color.map(|color| style! { "--member-role-color" => color })}
            data-flx="channel.member-list-item.name"
        >
            {&nickname}
        </span>
    };
    let is_menu_open = context_menu_open.get();
    let is_faded = !is_current_user && is_offline_status(&status) && !is_menu_open;
    let owner = if guild_id.is_some() { tr!("Community owner") } else { tr!("Group owner") };
    let content = jsx! {
        <FocusRingWrapper focusRingClassName={styles::memberFocusRing} data-flx="channel.member-list-item.focus-ring-wrapper">
            <button
                type="button"
                className={cx![
                    styles::button,
                    (is_faded, styles::buttonOffline),
                    (is_menu_open, styles::buttonContextMenuOpen),
                ]}
                onContextMenu={handle_context_menu}
                data-member-list-focus-item="true"
                data-flx="channel.member-list-item.button.context-menu"
            >
                <div className={styles::grid} data-flx="channel.member-list-item.grid">
                    <span className={styles::content} data-flx="channel.member-list-item.content">
                        <div className={styles::avatarContainer} data-flx="channel.member-list-item.avatar-container">
                            // `ListStatusAwareAvatar`
                            <StatusAwareAvatar
                                user={Some(user.clone())}
                                size={MEMBER_AVATAR_SIZE}
                                isTyping={is_typing}
                                showOffline={is_current_user || is_typing}
                                guildId={guild_id}
                                status={&status}
                                isMobile={is_mobile}
                                avatarUrl={avatar_url(false).flatten()}
                                hoverAvatarUrl={avatar_url(true).flatten()}
                                animateStatusCutout={true}
                            />
                        </div>
                        <div className={styles::userInfoContainer} data-flx="channel.member-list-item.user-info-container">
                            <div className={styles::nameContainer} data-flx="channel.member-list-item.name-container">
                                {with_tooltip(is_name_overflowing.then_some(nickname), name_content)}
                                {show_owner_crown.then(|| jsx! {
                                    <div className={styles::ownerIcon} data-flx="channel.member-list-item.owner-icon">
                                        <Tooltip text={owner}>
                                            <CrownIcon className={styles::crownIcon} data-flx="channel.member-list-item.crown-icon" />
                                        </Tooltip>
                                    </div>
                                })}
                                {user.bot.then(|| jsx! { <UserTag className={styles::userTag} system={user.system} /> })}
                            </div>
                            <CompactMemberCustomStatus customStatus={custom_status} userId={id} className={styles::memberCustomStatus} />
                            <span className={styles::statusLabel} data-flx="channel.member-list-item.status-label">
                                {format!(", {}", status_type_label(&status))}
                            </span>
                        </div>
                    </span>
                </div>
            </button>
        </FocusRingWrapper>
    };
    member_popout(MemberPopout { user, guild: guild_id, member: guild_member, channel: channel_id, child: content })
}
