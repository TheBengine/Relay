// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/navigation/commands/NavigationCommands.ts

use crate::channel::link_channel_commands::{open_link_channel, OpenLinkChannelOptions};
use crate::navigation::navigation::{navigation, NavigationMode};
use base::constants::channel_constants::channel_types;
use base::Id;

fn navigate_to_channel_now(guild_id: Option<Id>, channel_id: Option<Id>, message_id: Option<Id>, mode: NavigationMode) {
    match guild_id {
        None | Some(Id::ME) => navigation().navigate_to_dm(channel_id, message_id, mode),
        Some(Id::FAVORITES) => navigation().navigate_to_favorites(channel_id, message_id, mode),
        Some(guild_id) => navigation().navigate_to_guild(guild_id, channel_id, message_id, mode),
    }
}

fn should_intercept_guild_channel_navigation(channel_id: Option<Id>) -> bool {
    let Some(channel) = channel_id.and_then(|id| crate::channels().get_channel(id)) else { return false };
    channel.kind == channel_types::GUILD_LINK && open_link_channel(&channel, OpenLinkChannelOptions::default())
}

fn get_guild_selection_channel_id(guild_id: Id, channel_id: Option<Id>) -> Option<Id> {
    let Some(channel) = crate::channels().get_channel(channel_id?) else { return channel_id };
    if matches!(channel.kind, channel_types::GUILD_CATEGORY | channel_types::GUILD_LINK) {
        return None;
    }
    let belongs = match guild_id {
        Id::ME => channel.is_private(),
        Id::FAVORITES => !channel.is_private(),
        guild_id => channel.guild_id == Some(guild_id),
    };
    channel_id.filter(|_| belongs)
}

pub fn select_channel(guild_id: Option<Id>, channel_id: Option<Id>, message_id: Option<Id>, mode: NavigationMode) {
    if !should_intercept_guild_channel_navigation(channel_id) {
        navigate_to_channel_now(guild_id, channel_id, message_id, mode);
    }
}

pub fn select_guild(guild_id: Id, channel_id: Option<Id>, mode: NavigationMode) {
    let channel_id = get_guild_selection_channel_id(guild_id, channel_id);
    if !should_intercept_guild_channel_navigation(channel_id) {
        navigate_to_channel_now(Some(guild_id), channel_id, None, mode);
    }
}

pub fn deselect_guild() {
    navigation().navigate_to_dm(None, None, NavigationMode::Push);
}

pub fn navigate_to_message(guild_id: Option<Id>, channel_id: Id, message_id: Id, mode: NavigationMode) {
    select_channel(guild_id, Some(channel_id), Some(message_id), mode);
}

/// The source's `mode` is `Replace` when it is not given.
pub fn clear_message_id_for_channel(channel_id: Id, mode: NavigationMode) {
    navigation().clear_message_id_for_channel(channel_id, mode);
}
