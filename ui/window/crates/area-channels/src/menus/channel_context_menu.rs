// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/ChannelContextMenu.tsx, items/ChannelMenuData.tsx and the mute line of items/ChannelMenuItems.tsx.
// Left out: what Relay does not offer (following, page links, link channels, ids, direct calls) and the developer's lines

use super::menu_actions::delete_channel;
use crate::channel::channel_create_modal_utils::{duplicate_channel, is_voice_like};
use crate::channel::channel_duplicate_modal;
use crate::invite::{invite_modal, invite_utils};
use base::constants::channel_constants::{channel_types, GUILD_TEXT_BASED_CHANNEL_TYPES};
use base::constants::notification_constants::message_notifications;
use base::wire::{self, Field};
use base::{tr, Id, Permissions};
use ui::dialogs::alerts::DeleteSubject;
use shared::mute_options::{create_mute_config, get_muted_text};
use shared::mute_target_menu_item::MuteTargetMenuItem;
use shared::unread_badges_submenu::unread_badges_submenu;
use state::forum::forum_read_state::{is_new_posts_unread_enabled, set_new_posts_unread_enabled};
use state::messaging::favorites::favorites;
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands::select_channel;
use state::read_state::read_state_commands::ack;
use state::slots::{self, Toast};
use state::user::user_guild_settings_commands::{update_channel_override, update_unread_badges_level};
use state::{advanced_settings, permission, read_states, user_guild_settings, Channel};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::{
    CopyIcon, CopyLinkIcon, DeleteIcon, FavoriteIcon, InviteIcon, MarkAsReadIcon, MessageUserIcon, NotificationSettingsIcon, SettingsIcon,
};
use ui::commands::context_menu_commands;
use ui::action_menu::{data_menu_items, menu_group, DataMenuRenderer, MenuData, MenuEntry, MenuGroup};
use ui::dialogs::alerts::show_generic_error_modal;
use ui_base::accessibility::accessibility;
use view::prelude::*;

fn toggle_favorite(channel: &Channel) {
    let is_favorite = rx::untracked(|| favorites().get_channel(channel.id)).is_some();
    let text = if is_favorite {
        favorites().remove_channel(channel.id);
        tr!("Removed from favourites")
    } else {
        favorites().add_channel(channel.id, channel.guild_id.unwrap_or(Id::ME), None);
        tr!("Added to favourites")
    };
    slots::TOAST.call(Toast { kind: "success", text });
}

fn open_chat(guild: Id, channel: Id) {
    if slots::SHOW_CHAT_OF_CALL.is_filled() {
        slots::SHOW_CHAT_OF_CALL.call(channel);
    }
    select_channel(Some(guild), Some(channel), None, NavigationMode::Push);
}

fn duplicate_at_once(guild: Id, channel: Rc<Channel>) {
    view::spawn(async move {
        let name = channel.name.as_deref().unwrap_or_default().to_owned();
        if duplicate_channel(guild, &channel, name, false).await.is_err() {
            let title = tr!("Couldn't duplicate this channel");
            show_generic_error_modal(Some(title), tr!("Something went wrong. Please try again in a moment."));
        }
    });
}

fn invite_items(guild: Id, channel: Id, on_close: Callback) -> Vec<MenuEntry> {
    if !invite_utils::can_invite_to_channel(Some(channel), Some(guild)) {
        return Vec::new();
    }
    let invite = with!((on_close) move || {
        on_close.run();
        invite_modal::open(channel);
    });
    let copy = with!((on_close) move || {
        let about = [("guild_id", guild), ("channel_id", channel)];
        slots::OPEN_RELAY_FLOW.call(("invite", about.into_iter().map(|(key, id)| (key.to_owned(), id.to_string().into())).collect()));
        on_close.run();
    });
    vec![
        MenuEntry::action(tr!("Invite people"), invite).icon(jsx! { <InviteIcon size={20} /> }),
        MenuEntry::action(tr!("Copy invitation to this channel"), copy).icon(jsx! { <CopyLinkIcon size={20} /> }),
    ]
}

/// "Notification settings" and what goes with it: below "Mute channel".
fn notification_items(channel: &Channel, guild: Id, on_close: Callback) -> Vec<MenuEntry> {
    let id = channel.id;
    let open = with!((on_close) move || {
        on_close.run();
        slots::OPEN_GUILD_NOTIFICATION_SETTINGS.call(guild);
    });
    let level = user_guild_settings().get_channel_override(Some(guild), id).and_then(|over| over.unread_badges);
    let usual = if channel.parent_id.is_some() { tr!("Category default") } else { tr!("Community default") };
    menu_group![
        MenuEntry::action(tr!("Notification settings"), open).icon(jsx! { <NotificationSettingsIcon size={20} /> }),
        advanced_settings().unread_badge_customization_enabled().then(|| {
            let set = move |level| update_unread_badges_level(Some(guild), level, Some(id), true);
            unread_badges_submenu(level.map_or(message_notifications::INHERIT, i64::from), usual, set)
        }),
    ]
}

fn before_notifications(channel: Rc<Channel>, guild: Id, was_unread: bool, on_close: Callback) -> MenuData {
    let id = channel.id;
    let chat = with!((on_close) move || {
        open_chat(guild, id);
        on_close.run();
    });
    let read = with!((on_close) move || {
        ack(id, true, true);
        on_close.run();
    });
    let offers_favorite = accessibility().show_favorites() && !channel.is_thread() && !channel.is_thread_only();
    let is_favorite = favorites().get_channel(id).is_some();
    let favorite = with!((on_close, channel) move || {
        on_close.run();
        toggle_favorite(&channel);
    });
    vec![
        menu_group![is_voice_like(channel.kind)
            .then(|| MenuEntry::action(tr!("Open chat"), chat).icon(jsx! { <MessageUserIcon size={20} /> }))],
        menu_group![
            was_unread.then(|| MenuEntry::action(tr!("Mark as read"), read).icon(jsx! { <MarkAsReadIcon size={20} /> })),
            offers_favorite.then(|| {
                let label = if is_favorite { tr!("Remove from favourites") } else { tr!("Add to favourites") };
                MenuEntry::action(label, favorite).icon(jsx! { <FavoriteIcon filled={is_favorite} size={20} /> })
            }),
        ],
        invite_items(guild, id, on_close.clone()),
    ]
}

pub fn ask_to_delete_channel(channel: &Channel) {
    let label = format!("#{}", channel.name.clone().unwrap_or_else(|| channel.id.to_string().into()));
    delete_channel(channel.id, tr!("Delete {channelLabel}? Can't be undone.", channelLabel = label), DeleteSubject::Channel);
}

fn after_notifications(channel: Rc<Channel>, guild: Id, on_close: Callback) -> MenuData {
    let id = channel.id;
    let can_manage = permission().can(Permissions::MANAGE_CHANNELS, &*channel);
    let can_edit = can_manage || is_voice_like(channel.kind) && permission().can(Permissions::UPDATE_RTC_REGION, &*channel);
    let edit = with!((on_close) move || {
        on_close.run();
        slots::OPEN_CHANNEL_SETTINGS.call((id, None));
    });
    let duplicate = with!((on_close, channel) move |event: MouseEvent| {
        on_close.run();
        if event.shift_key() {
            duplicate_at_once(guild, channel.clone());
        } else {
            channel_duplicate_modal::open(guild, channel.clone());
        }
    });
    let delete = with!((on_close, channel) move || {
        on_close.run();
        ask_to_delete_channel(&channel);
    });
    vec![
        menu_group![channel.is_thread_only().then(|| {
            let set = with!((channel) move |on| set_new_posts_unread_enabled(&channel, on));
            MenuEntry::checkbox(tr!("Show new posts as unread"), is_new_posts_unread_enabled(&channel), set)
        })],
        menu_group![
            can_edit.then(|| MenuEntry::action(tr!("Edit channel"), edit).icon(jsx! { <SettingsIcon size={20} /> })),
            can_manage.then(|| MenuEntry::action(tr!("Duplicate channel"), duplicate).icon(jsx! { <CopyIcon size={20} /> })),
        ],
        menu_group![can_manage.then(|| MenuEntry::action(tr!("Delete channel"), delete).icon(jsx! { <DeleteIcon size={20} /> }).danger())],
    ]
}

#[component]
pub fn MuteChannelMenuItem(channel: Id, guild: Id, on_close: Callback) -> Node {
    let over = user_guild_settings().get_channel_override(Some(guild), channel);
    let muted = over.as_ref().is_some_and(|over| over.muted);
    let muted_text = get_muted_text(muted, over.as_ref().and_then(|over| over.mute_config.as_ref()));
    let mute = with!((on_close) move |duration: Option<f64>| {
        let updates = wire::ChannelOverride { muted: Field::Is(true), mute_config: create_mute_config(duration), ..Default::default() };
        update_channel_override(Some(guild), channel, Some(&updates), true);
        on_close.run();
    });
    let unmute = move || {
        let updates = wire::ChannelOverride { muted: Field::Is(false), mute_config: Field::Null, ..Default::default() };
        update_channel_override(Some(guild), channel, Some(&updates), true);
        on_close.run();
    };
    jsx! {
        <MuteTargetMenuItem show_unmute={muted} muted_text={muted_text} mute_label={tr!("Mute channel")} unmute_label={tr!("Unmute channel")}
            on_mute={mute} on_unmute={unmute} />
    }
}

#[component]
pub fn ChannelContextMenu(channel: Rc<Channel>, on_close: Callback) -> Node {
    let id = channel.id;
    // Stays while the menu is open, though the channel may be read meanwhile.
    let was_unread = use_memo(id, move || rx::untracked(|| read_states().has_unread(id)));
    let is_text = matches!(channel.kind, channel_types::GUILD_TEXT | channel_types::GUILD_ANNOUNCEMENT);
    let Some(guild) = channel.guild_id.filter(|_| is_text || is_voice_like(channel.kind) || channel.is_thread_only()) else {
        return Node::Empty;
    };
    let can_mute = GUILD_TEXT_BASED_CHANNEL_TYPES.contains(&channel.kind) || channel.is_thread_only();
    let notifications = notification_items(&channel, guild, on_close.clone());
    jsx! {
        <>
            <DataMenuRenderer groups={before_notifications(channel.clone(), guild, was_unread, on_close.clone())} />
            <MenuGroup>
                {can_mute.then(|| jsx! { <MuteChannelMenuItem channel={id} guild={guild} on_close={&on_close} /> })}
                {data_menu_items(notifications, &[])}
            </MenuGroup>
            <DataMenuRenderer groups={after_notifications(channel, guild, on_close)} />
        </>
    }
}

/// For [`slots::CHANNEL_MENU`]: opened from elsewhere, such as a mention in a message.
pub fn open(asked: slots::ChannelMenu) {
    let slots::ChannelMenu { channel, event, opened } = asked;
    let Some(channel) = rx::untracked(|| state::channels().get_channel(channel)) else { return };
    let Some(event) = MouseEvent::outside(event) else { return };
    let gone = opened.clone();
    let options = ui::state::context_menu::ContextMenuConfig { on_close: Some(Callback::new(move |()| gone.call(false))), ..Default::default() };
    let render = move |on_close: Callback| jsx! { <ChannelContextMenu channel={&channel} on_close={on_close} /> };
    context_menu_commands::open_from_event(&event, render, options);
    opened.call(true);
}
