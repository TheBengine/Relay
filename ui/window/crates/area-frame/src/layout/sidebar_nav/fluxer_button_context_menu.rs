// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/FluxerButtonContextMenu.tsx and `BulkDMSettingsMenuItems` of items/BulkSettingsMenuItems.tsx

use crate::rail_preferences::sidebar_preferences;
use base::constants::notification_constants::message_notifications;
use base::constants::user_constants::{group_dm_add_permission_flags, incoming_call_flags};
use base::wire::{ChannelOverride, Field, UserSettings};
use base::{tr, Id};
use shared::mute_options::{create_mute_config, get_mute_duration_options};
use state::read_state::read_state_commands::bulk_ack_channels;
use state::slots::{MenuFor, BULK_GUILD_SETTINGS_MENU_ITEMS};
use state::threads::unread_threads::get_unread_thread_ids;
use state::user::user_guild_settings_commands::bulk_update_channel_overrides;
use state::user::user_settings_commands;
use state::{channels, guilds, read_states, runtime_config};
use ui::action_menu::context_menu_icons::{HideIcon, MarkAsReadIcon, ViewDetailsIcon};
use ui::action_menu::{CheckboxItem, MenuGroup, MenuItem, SubMenu};
use view::prelude::*;

#[component]
fn BulkDMSettingsMenuItems(channels: Vec<Id>, on_close: Callback) -> Node {
    let is_empty = channels.is_empty();
    let line = |label: Str, over: ChannelOverride| {
        let click = with!((channels, on_close) move || {
            bulk_update_channel_overrides(None, &channels, Some(&over), true);
            on_close.run();
        });
        jsx! { <MenuItem key={label.clone()} onClick={click}>{label.clone()}</MenuItem> }
    };
    let none = ChannelOverride::default;
    let muted = |duration| ChannelOverride { muted: Field::Is(true), mute_config: create_mute_config(duration), ..none() };
    let durations: Vec<_> = get_mute_duration_options().into_iter().map(|(label, duration)| line(label, muted(duration))).collect();
    let level = |level| ChannelOverride { message_notifications: Field::Is(level), ..none() };
    let privacy = |label: Str, sent: UserSettings| {
        let click = with!((on_close) move || {
            let sent = sent.clone();
            view::spawn(async move {
                // The settings show what the server has; a refusal changes nothing.
                let _ = user_settings_commands::update(sent).await;
            });
            on_close.run();
        });
        jsx! { <MenuItem onClick={click}>{label}</MenuItem> }
    };
    let calls = |flags| UserSettings { incoming_call_flags: Field::Is(flags), ..Default::default() };
    let groups = |flags| UserSettings { group_dm_add_permission_flags: Field::Is(flags), ..Default::default() };
    jsx! {
        <>
            <SubMenu label={tr!("Mute DMs")} disabled={is_empty}>
                <MenuGroup>{durations}</MenuGroup>
                <MenuGroup>{line(tr!("Unmute DMs"), ChannelOverride { muted: Field::Is(false), mute_config: Field::Null, ..none() })}</MenuGroup>
            </SubMenu>
            <SubMenu label={tr!("DM notification settings")} disabled={is_empty}>
                <MenuGroup>
                    {line(tr!("All messages"), level(message_notifications::ALL_MESSAGES))}
                    {line(tr!("Only mentions"), level(message_notifications::ONLY_MENTIONS))}
                    {line(tr!("Nothing"), level(message_notifications::NO_MESSAGES))}
                </MenuGroup>
            </SubMenu>
            <SubMenu label={tr!("DM privacy settings")}>
                <MenuGroup>
                    {privacy(tr!("Incoming calls: nobody"), calls(incoming_call_flags::NOBODY))}
                    {privacy(tr!("Incoming calls: friends only"), calls(incoming_call_flags::FRIENDS_ONLY))}
                    {privacy(tr!("Incoming calls: everyone"), calls(incoming_call_flags::EVERYONE))}
                </MenuGroup>
                <MenuGroup>
                    {privacy(tr!("Group chat adds: nobody"), groups(group_dm_add_permission_flags::NOBODY))}
                    {privacy(tr!("Group chat adds: friends only"), groups(group_dm_add_permission_flags::FRIENDS_ONLY))}
                    {privacy(tr!("Group chat adds: everyone"), groups(group_dm_add_permission_flags::EVERYONE))}
                </MenuGroup>
            </SubMenu>
        </>
    }
}

fn unread_in_communities(communities: &[Id]) -> Vec<Id> {
    let mut unread = Vec::new();
    for guild in communities {
        let channels = channels().get_guild_channels(*guild);
        unread.extend(channels.iter().map(|channel| channel.id).filter(|id| read_states().is_unread_or_mentioned(*id)));
        unread.extend(get_unread_thread_ids(*guild));
    }
    unread
}

/// Of the button with Relay's sign.
#[component]
pub fn FluxerButtonContextMenu(on_close: Callback) -> Node {
    let preferences = sidebar_preferences();
    let is_collapsed = preferences.inline_dms_collapsed.get();
    let has_dms = !runtime_config().direct_messages_disabled();
    let communities: Vec<Id> = guilds().get_guilds().iter().map(|guild| guild.id).collect();
    let dms: Vec<Id> = channels().dm_channels().iter().map(|channel| channel.id).collect();
    let mark_read = |label: Str, unread: Vec<Id>| {
        let disabled = unread.is_empty();
        let click = with!((on_close) move || {
            let unread = unread.clone();
            view::spawn(async move { bulk_ack_channels(&unread).await });
            on_close.run();
        });
        jsx! { <MenuItem icon={jsx! { <MarkAsReadIcon /> }} onClick={click} disabled={disabled}>{label}</MenuItem> }
    };
    let toggle_list = with!((on_close) move || {
        preferences.toggle_inline_dms_collapsed();
        on_close.run();
    });
    let unread_dms: Vec<Id> = dms.iter().copied().filter(|id| read_states().has_unread(*id)).collect();
    let of_dms = has_dms.then(|| jsx! {
        <>
            {mark_read(tr!("Mark all DMs as read"), unread_dms)}
            <MenuItem icon={if is_collapsed { jsx! { <ViewDetailsIcon /> } } else { jsx! { <HideIcon /> } }} onClick={toggle_list}>
                {if is_collapsed { tr!("Show inline DM list") } else { tr!("Collapse inline DM list") }}
            </MenuItem>
            <CheckboxItem checked={preferences.show_collapsed_unread_dms_badge.get()}
                onCheckedChange={|shown: bool| sidebar_preferences().show_collapsed_unread_dms_badge.set(shown)}>
                {tr!("Show unread DM count when collapsed")}
            </CheckboxItem>
        </>
    });
    let of_friends = (!runtime_config().friends_disabled()).then(|| jsx! {
        <CheckboxItem checked={preferences.show_incoming_friend_request_badge.get()}
            onCheckedChange={|shown: bool| sidebar_preferences().show_incoming_friend_request_badge.set(shown)}>
            {tr!("Show incoming friend request count")}
        </CheckboxItem>
    });
    let unread = unread_in_communities(&communities);
    jsx! {
        <>
            <MenuGroup>
                {of_dms}
                {of_friends}
                {mark_read(tr!("Mark all communities as read"), unread)}
            </MenuGroup>
            <MenuGroup>
                {BULK_GUILD_SETTINGS_MENU_ITEMS.call(MenuFor { about: communities, on_close: on_close.clone() })}
            </MenuGroup>
            {has_dms.then(|| jsx! { <MenuGroup><BulkDMSettingsMenuItems channels={dms} on_close={on_close} /></MenuGroup> })}
        </>
    }
}
