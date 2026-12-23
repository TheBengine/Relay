// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/FavoritesChannelContextMenu.tsx and `ChannelNotificationSettingsMenuItem` of
// items/ChannelMenuItems.tsx. Left out: link channels, ids and what Relay does not offer

use super::favorite_name_modals;
use crate::channel::channel_create_modal_utils::is_voice_like;
use crate::invite::{invite_modal, invite_utils};
use crate::menus::channel_context_menu::{ask_to_delete_channel, MuteChannelMenuItem};
use crate::menus::channel_notification_settings::{default_level_item, notification_level_items, notification_levels};
use base::constants::notification_constants::message_notifications;
use base::{tr, Id, Permissions};
use shared::mute_options::get_notification_settings_label;
use state::messaging::channel_textarea_focus_utils::focus_channel_textarea_after_navigation;
use state::messaging::favorites::{favorites, FavoriteChannel};
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands::select_channel;
use state::read_state::read_state_commands::ack;
use state::slots::{self, Toast};
use state::{permission, read_states, Channel};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::{
    ChangeNicknameIcon, DeleteIcon, InviteIcon, MarkAsReadIcon, OpenInCommunityIcon, RemoveFromFavoritesIcon, SettingsIcon,
};
use ui::action_menu::{menu_group, DataMenuRenderer, MenuData, MenuEntry, MenuGroup, SubMenu};
use view::prelude::*;

/// What the channel notifies about, and the settings of its community when the line itself is picked.
#[component]
fn ChannelNotificationSettingsMenuItem(channel: Rc<Channel>, guild: Id, on_close: Callback) -> Node {
    let levels = notification_levels(&channel);
    let current = if levels.own == message_notifications::INHERIT { levels.usual } else { levels.own };
    let open = move || {
        slots::OPEN_GUILD_NOTIFICATION_SETTINGS.call(guild);
        on_close.run();
    };
    jsx! {
        <SubMenu label={tr!("Notification settings")} hint={get_notification_settings_label(current)} onTriggerSelect={open}>
            <MenuGroup>{default_level_item(&channel, levels)}{notification_level_items(&channel, levels)}</MenuGroup>
        </SubMenu>
    }
}

/// "Move to" another of the favourites' categories, or to none.
fn move_entry(favorite: &FavoriteChannel, on_close: Callback) -> Option<MenuEntry> {
    let id = favorite.channel_id;
    let to = |category: Option<Str>| with!((on_close) move || {
        let behind_all = favorites().get_channels_in_category(category.as_deref()).len();
        favorites().move_channel(id, category.clone(), behind_all);
        on_close.run();
    });
    let mut places = Vec::new();
    if favorite.parent_id.is_some() {
        places.push(MenuEntry::action(tr!("Uncategorised"), to(None)));
    }
    let others = favorites().sorted_categories().into_iter().filter(|one| Some(&one.id) != favorite.parent_id.as_ref());
    places.extend(others.map(|one| MenuEntry::action(one.name, to(Some(one.id)))));
    (!places.is_empty()).then(|| MenuEntry::submenu(tr!("Move to"), places))
}

fn before_mute(favorite: &FavoriteChannel, channel: &Rc<Channel>, on_close: Callback) -> MenuData {
    let id = channel.id;
    let read = with!((on_close) move || {
        ack(id, true, true);
        on_close.run();
    });
    let invite = with!((on_close) move || {
        on_close.run();
        invite_modal::open(id);
    });
    let can_invite = channel.guild_id.is_some() && invite_utils::can_invite_to_channel(Some(id), channel.guild_id);
    let shown_name = favorite.nickname.clone().filter(|name| !name.is_empty()).or_else(|| channel.name.clone()).unwrap_or_default();
    let rename = with!((on_close) move || {
        on_close.run();
        favorite_name_modals::open_rename(shown_name.clone(), move |name| favorites().set_channel_nickname(id, Some(name).filter(|name| !name.is_empty())));
    });
    let open_there = channel.guild_id.map(|guild| {
        let open = with!((on_close) move || {
            select_channel(Some(guild), Some(id), None, NavigationMode::Push);
            on_close.run();
            focus_channel_textarea_after_navigation(id);
        });
        MenuEntry::action(tr!("Open in community"), open).icon(jsx! { <OpenInCommunityIcon /> })
    });
    vec![
        menu_group![
            channel.guild_id.map(|_| {
                MenuEntry::action(tr!("Mark as read"), read).icon(jsx! { <MarkAsReadIcon /> }).disabled(!read_states().has_unread(id))
            }),
            can_invite.then(|| MenuEntry::action(tr!("Invite people"), invite).icon(jsx! { <InviteIcon /> })),
        ],
        menu_group![
            MenuEntry::action(tr!("Change nickname"), rename).icon(jsx! { <ChangeNicknameIcon /> }),
            open_there,
            move_entry(favorite, on_close),
        ],
    ]
}

fn after_mute(channel: &Rc<Channel>, on_close: Callback) -> MenuData {
    let id = channel.id;
    let in_guild = channel.guild_id.is_some();
    let can_manage = in_guild && permission().can(Permissions::MANAGE_CHANNELS, &**channel);
    let can_edit = can_manage || in_guild && is_voice_like(channel.kind) && permission().can(Permissions::UPDATE_RTC_REGION, &**channel);
    let edit = with!((on_close) move || {
        on_close.run();
        slots::OPEN_CHANNEL_SETTINGS.call((id, None));
    });
    let channel = channel.clone();
    let delete = with!((on_close) move || {
        on_close.run();
        ask_to_delete_channel(&channel);
    });
    let remove = move || {
        favorites().remove_channel(id);
        slots::TOAST.call(Toast { kind: "success", text: tr!("Channel removed from favourites") });
        on_close.run();
    };
    vec![
        menu_group![
            can_edit.then(|| MenuEntry::action(tr!("Edit channel"), edit).icon(jsx! { <SettingsIcon /> })),
            can_manage.then(|| MenuEntry::action(tr!("Delete channel"), delete).icon(jsx! { <DeleteIcon /> }).danger()),
        ],
        menu_group![MenuEntry::action(tr!("Remove from favourites"), remove).icon(jsx! { <RemoveFromFavoritesIcon /> }).danger()],
    ]
}

#[component]
pub fn FavoritesChannelContextMenu(favorite: FavoriteChannel, channel: Rc<Channel>, on_close: Callback) -> Node {
    let mute = channel.guild_id.map(|guild| jsx! {
        <MenuGroup>
            <MuteChannelMenuItem channel={channel.id} guild={channel.guild_id} on_close={&on_close} />
            <ChannelNotificationSettingsMenuItem channel={channel.clone()} guild={guild} on_close={&on_close} />
        </MenuGroup>
    });
    jsx! {
        <>
            <DataMenuRenderer groups={before_mute(&favorite, &channel, on_close.clone())} />
            {mute}
            <DataMenuRenderer groups={after_mute(&channel, on_close)} />
        </>
    }
}
