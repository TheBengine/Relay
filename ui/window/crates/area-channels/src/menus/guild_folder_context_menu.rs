// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/GuildFolderContextMenu.tsx and `BulkGuildSettingsMenuItems` of items/BulkSettingsMenuItems.tsx

use super::guild_context_menu::mark_guild_as_read;
use base::constants::notification_constants::message_notifications;
use base::wire::{self, Field, UserGuildSettings};
use base::{tr, Id};
use shared::mute_options::{create_mute_config, get_mute_duration_options};
use state::user::user_guild_settings_commands::bulk_update_guild_settings;
use state::user::user_settings_commands;
use state::{guild_read_state, slots, user_settings, Guild};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::{MarkAsReadIcon, SettingsIcon};
use ui::action_menu::{MenuGroup, MenuItem, SubMenu};
use view::prelude::*;

/// Lets the people, or the bots, of these communities write directly, or not.
fn set_direct_messages(guilds: &[Id], bots: bool, allow: bool) {
    let settings = user_settings();
    let before = rx::untracked(|| if bots { settings.bot_restricted_guilds() } else { settings.restricted_guilds() });
    let mut restricted: Vec<Id> = before.iter().copied().filter(|id| !guilds.contains(id)).collect();
    if !allow {
        restricted.extend(guilds);
    }
    let restricted = Field::Is(restricted);
    let sent = if bots {
        wire::UserSettings { bot_restricted_guilds: restricted, ..Default::default() }
    } else {
        wire::UserSettings { restricted_guilds: restricted, ..Default::default() }
    };
    view::spawn(async move {
        // The settings show what the server has; a refusal changes nothing.
        let _ = user_settings_commands::update(sent).await;
    });
}

#[component]
pub fn BulkGuildSettingsMenuItems(guilds: Vec<Id>, on_close: Callback) -> Node {
    let is_empty = guilds.is_empty();
    let line = |label: Str, updates: UserGuildSettings| {
        let click = with!((guilds, on_close) move || {
            let ids: Vec<_> = guilds.iter().copied().map(Some).collect();
            bulk_update_guild_settings(&ids, &updates);
            on_close.run();
        });
        jsx! { <MenuItem key={label.clone()} onClick={click}>{label.clone()}</MenuItem> }
    };
    let none = UserGuildSettings::default;
    let muted = |duration| UserGuildSettings { muted: Field::Is(true), mute_config: create_mute_config(duration), ..none() };
    let durations: Vec<_> = get_mute_duration_options().into_iter().map(|(label, duration)| line(label, muted(duration))).collect();
    let mute = jsx! {
        <>
            <MenuGroup>{durations}</MenuGroup>
            <MenuGroup>{line(tr!("Unmute communities"), UserGuildSettings { muted: Field::Is(false), mute_config: Field::Null, ..none() })}</MenuGroup>
            <MenuGroup>
                {line(tr!("Hide muted channels"), UserGuildSettings { hide_muted_channels: Field::Is(true), ..none() })}
                {line(tr!("Show muted channels"), UserGuildSettings { hide_muted_channels: Field::Is(false), ..none() })}
            </MenuGroup>
        </>
    };
    let level = |level| UserGuildSettings { message_notifications: Field::Is(level), ..none() };
    let everyone = |suppress| UserGuildSettings { suppress_everyone: Field::Is(suppress), ..none() };
    let notifications = jsx! {
        <>
            <MenuGroup>
                {line(tr!("All messages"), level(message_notifications::ALL_MESSAGES))}
                {line(tr!("Only mentions"), level(message_notifications::ONLY_MENTIONS))}
                {line(tr!("Nothing"), level(message_notifications::NO_MESSAGES))}
            </MenuGroup>
            <MenuGroup>
                {line(tr!("Suppress {everyoneMention} and {hereMention}", everyoneMention = "@everyone", hereMention = "@here"), everyone(true))}
                {line(tr!("Allow {everyoneMention} and {hereMention}", everyoneMention = "@everyone", hereMention = "@here"), everyone(false))}
                {line(tr!("Suppress role mentions"), UserGuildSettings { suppress_roles: Field::Is(true), ..none() })}
                {line(tr!("Allow role mentions"), UserGuildSettings { suppress_roles: Field::Is(false), ..none() })}
            </MenuGroup>
            <MenuGroup>
                {line(tr!("Enable mobile push notifications"), UserGuildSettings { mobile_push: Field::Is(true), ..none() })}
                {line(tr!("Disable mobile push notifications"), UserGuildSettings { mobile_push: Field::Is(false), ..none() })}
            </MenuGroup>
        </>
    };
    let privacy_line = |label: Str, bots: bool, allow: bool| {
        let click = with!((guilds, on_close) move || {
            set_direct_messages(&guilds, bots, allow);
            on_close.run();
        });
        jsx! { <MenuItem onClick={click}>{label}</MenuItem> }
    };
    let privacy = (!state::runtime_config().direct_messages_disabled()).then(|| jsx! {
        <SubMenu label={tr!("Community privacy settings")} disabled={is_empty}>
            <MenuGroup>
                {privacy_line(tr!("Allow direct messages"), false, true)}
                {privacy_line(tr!("Block direct messages"), false, false)}
            </MenuGroup>
            <MenuGroup>
                {privacy_line(tr!("Allow bot direct messages"), true, true)}
                {privacy_line(tr!("Block bot direct messages"), true, false)}
            </MenuGroup>
        </SubMenu>
    });
    jsx! {
        <>
            <SubMenu label={tr!("Mute communities")} disabled={is_empty}>{mute}</SubMenu>
            <SubMenu label={tr!("Community notification settings")} disabled={is_empty}>{notifications}</SubMenu>
            {privacy}
        </>
    }
}

#[component]
pub fn GuildFolderContextMenu(folder: Option<i64>, guilds: Vec<Rc<Guild>>, on_close: Callback) -> Node {
    let ids: Vec<Id> = guilds.iter().map(|guild| guild.id).collect();
    let has_unreads = ids.iter().any(|id| guild_read_state().guild_is_unread(*id) || guild_read_state().guild_unread_ignoring_mute(*id));
    let read = with!((ids, on_close) move || {
        ids.iter().copied().for_each(mark_guild_as_read);
        on_close.run();
    });
    let settings = with!((on_close) move || {
        if let Some(folder) = folder {
            slots::OPEN_GUILD_FOLDER_SETTINGS.call(folder);
        }
        on_close.run();
    });
    jsx! {
        <>
            <MenuGroup>
                <MenuItem icon={jsx! { <MarkAsReadIcon /> }} onClick={read} disabled={!has_unreads}>{tr!("Mark folder as read")}</MenuItem>
            </MenuGroup>
            <MenuGroup><BulkGuildSettingsMenuItems guilds={ids} on_close={on_close} /></MenuGroup>
            <MenuGroup><MenuItem icon={jsx! { <SettingsIcon /> }} onClick={settings}>{tr!("Folder settings")}</MenuItem></MenuGroup>
        </>
    }
}
