// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/FavoritesChannelListContent.tsx: FavoriteChannelResolvedItem

use super::favorites_channel_menu::FavoritesChannelContextMenu;
use super::favorites_drag::{use_favorite_drag_and_drop, FavoriteDragItem};
use crate::from_slots;
use crate::channel::channel_icon::ChannelIcon;
use crate::invite::{invite_modal, invite_utils};
use crate::layout::channel_item_content::ChannelItemIcon;
use crate::layout::channel_unread_state::{get_channel_unread_state, ChannelUnreadStateInput};
use crate::layout::generic_channel_item::GenericChannelItem;
use base::{tr, Id};
use css::{ChannelItem as item_styles, FavoritesChannelListContent as styles};
use icons::UserPlusIcon;
use router::use_location;
use shared::avatars::StatusAwareAvatar;
use shared::controls::{group_dm_avatar, SmallMentionBadge};
use shared::direct_selection_origin::{mark_direct_selection, peek_direct_selection, DirectSelectionSurface};
use shared::avatars::GuildIcon;
use shared::use_channel_hover_preload::use_channel_hover_preload;
use state::channel::channel_utils::get_dm_display_name;
use state::channel::link_channel_commands::open_link_channel;
use state::messaging::favorites::FavoriteChannel;
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands::select_channel;
use state::navigation::routes;
use state::{read_states, user_guild_settings, users, Channel, Guild};
use std::rc::Rc;
use ui::commands::context_menu_commands;
use ui_base::accessibility::accessibility;
use ui_base::state::keyboard_mode;
use view::prelude::*;

/// The person, the group or the community it belongs to.
fn picture(channel: &Rc<Channel>, guild: Option<&Rc<Guild>>) -> Node {
    if channel.is_group_dm() {
        return group_dm_avatar(channel, 24);
    }
    let recipient = channel.recipient_ids.first().copied().filter(|_| channel.is_dm());
    if let Some(user) = recipient.and_then(|id| users().get_user(id)) {
        let is_typing = from_slots::typing_users(channel.id).iter().any(|typing| typing.id == user.id);
        return jsx! { <StatusAwareAvatar user={Some(user)} size={24} isTyping={is_typing} className={styles::avatar} /> };
    }
    match guild {
        Some(guild) => jsx! {
            <GuildIcon id={guild.id} name={guild.name.clone()} icon={guild.icon.clone()} className={styles::avatar} sizePx={24.0} aria-hidden={true} />
        },
        None => jsx! {
            <div className={styles::avatarPlaceholder} aria-hidden={true}
                data-flx="app.favorites-channel-list-content.favorite-channel-item.div--4">{tr!("DM")}</div>
        },
    }
}

#[component]
pub fn FavoriteChannelRow(favorite: FavoriteChannel, channel: Rc<Channel>, guild: Option<Rc<Guild>>) -> Node {
    let id = channel.id;
    let settings = user_guild_settings();
    let element = use_ref(|| None::<web::Element>);
    let is_focused = use_state(|| false);
    let is_selected = routes::favorites_channel(id) == use_location().pathname();
    use_effect(is_selected, move || {
        if is_selected && !peek_direct_selection(DirectSelectionSurface::FavoritesList) {
            if let Some(element) = element.get() {
                let nearest = web::ScrollIntoViewOptions::new();
                nearest.set_block(web::ScrollLogicalPosition::Nearest);
                element.scroll_into_view_with_scroll_into_view_options(&nearest);
            }
        }
    });
    let dnd = use_favorite_drag_and_drop(FavoriteDragItem::Channel { id, parent: favorite.parent_id.clone() });
    let is_over = dnd.over.is_some();
    let connect = dnd.row_ref.clone();
    let row_ref = use_callback(connect.clone(), move |node: Option<web::Element>| {
        element.set(node.clone());
        connect.call(node);
    });

    let is_directly_muted = channel.guild_id.is_some() && settings.is_channel_directly_muted(channel.guild_id, id);
    let mention_count = read_states().get_mention_count(id);
    let unread = get_channel_unread_state(ChannelUnreadStateInput {
        has_unread: read_states().has_unread(id),
        mention_count,
        is_muted: is_directly_muted || settings.is_parent_category_muted(channel.guild_id, id),
        show_faded_unread_on_muted_channels: accessibility().show_faded_unread_on_muted_channels(),
        unread_badges_level: channel.guild_id.and_then(|_| settings.resolved_unread_badges_level(&channel)),
    });
    let own_name = if channel.is_private() { Some(get_dm_display_name(&channel)) } else { channel.name.clone() };
    let not_empty = |name: &Str| !name.is_empty();
    let name = favorite.nickname.clone().filter(not_empty).or(own_name.filter(not_empty)).unwrap_or_else(|| tr!("Unknown channel"));

    let preload = use_channel_hover_preload(Some(channel.clone()), channel.guild_id, !channel.is_voice_like());
    let preload_now = preload.preload_channel_now.clone();
    let click = with!((channel) move || {
        if open_link_channel(&channel, Default::default()) {
            return;
        }
        mark_direct_selection(DirectSelectionSurface::FavoritesList);
        preload_now.run();
        select_channel(Some(Id::FAVORITES), Some(id), None, NavigationMode::Push);
    });
    let open_menu = with!((favorite, channel) move |event: MouseEvent| {
        let menu = with!((favorite, channel) move |on_close: Callback| jsx! {
            <FavoritesChannelContextMenu favorite={favorite.clone()} channel={channel.clone()} onClose={on_close} />
        });
        context_menu_commands::open_from_event(&event, menu, Default::default());
    });
    let can_invite = channel.guild_id.is_some() && invite_utils::can_invite_to_channel(Some(id), channel.guild_id);
    let extra = unread.should_show_unread_indicator.then(|| jsx! {
        <div className={cx![item_styles::unreadIndicator, (unread.is_unread_indicator_muted, item_styles::unreadIndicatorMuted)]}
            data-flx="app.favorites-channel-list-content.favorite-channel-item.div--2" />
    });
    let (schedule, cancel) = (preload.schedule_channel_preload.clone(), preload.cancel_channel_preload.clone());
    jsx! {
        <GenericChannelItem innerRef={row_ref} containerClassName={styles::favoriteItemContainer}
            style={style! { "opacity" => if dnd.is_dragging { 0.5 } else { 1.0 } }} isOver={is_over} dropIndicator={dnd.drop_indicator}
            extraContent={extra}
            className={cx![
                styles::favoriteItem,
                if is_selected { styles::favoriteItemSelected } else { styles::favoriteItemDefault },
                (is_over, styles::favoriteItemOver),
                (is_directly_muted, styles::favoriteItemMuted),
                (keyboard_mode().enabled() && is_focused.get(), styles::keyboardFocus),
            ]}
            isSelected={is_selected} onClick={click} onContextMenu={open_menu} onFocus={move || is_focused.set(true)}
            onBlur={move || is_focused.set(false)} onMouseEnter={move || schedule.run()} onMouseLeave={move || cancel.run()}>
            <div className={styles::avatarContainer} data-flx="app.favorites-channel-list-content.favorite-channel-item.div--3">
                {picture(&channel, guild.as_ref())}
                {(!channel.is_private()).then(|| jsx! {
                    <div className={cx![styles::channelBadge, (is_selected, styles::channelBadgeSelected)]}
                        data-flx="app.favorites-channel-list-content.favorite-channel-item.div--5">
                        <ChannelIcon channel={channel.clone()} className={cx![styles::channelBadgeIcon, (is_selected, styles::channelBadgeSelectedIcon)]}
                            data_flx="app.favorites-channel-list-content.favorite-channel-resolved-item.channel-icon" />
                    </div>
                })}
            </div>
            <span className={styles::displayName} data-flx="app.favorites-channel-list-content.favorite-channel-item.span--2">{name}</span>
            <div className={styles::actionsContainer} data-flx="app.favorites-channel-list-content.favorite-channel-item.div--6">
                {can_invite.then(|| jsx! {
                    <div className={styles::hoverAffordance} data-flx="app.favorites-channel-list-content.favorite-channel-item.div--7">
                        <ChannelItemIcon icon={UserPlusIcon::ICON} label={tr!("Invite people")} onClick={move || invite_modal::open(id)} selected={is_selected} />
                    </div>
                })}
                {unread.has_mentions.then(|| jsx! { <SmallMentionBadge mentionCount={mention_count} /> })}
            </div>
        </GenericChannelItem>
    }
}
