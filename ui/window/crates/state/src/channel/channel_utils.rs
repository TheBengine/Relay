// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/utils/ChannelUtils.tsx

use crate::channel::channel::Channel;
use crate::channel::channel_message_descriptors::unknown_channel_descriptor;
use crate::channel::channel_ordering::compare_channel_position;
use crate::user::nickname_utils::{get_nickname, NameScope};
use crate::{channel_display_name, users};
use base::constants::channel_constants::channel_types;
use base::{tr, Id, Str};
use std::cmp::Ordering;

/// `FLUXERBOT_ID`
const FLUXERBOT_ID: Id = Id(0);

pub fn compare_channels(a: &Channel, b: &Channel) -> Ordering {
    compare_channel_position(a, b)
}

/// What kind of channel it is, in words.
pub fn get_name(channel: &Channel) -> Str {
    match (channel.kind, channel.nsfw) {
        (channel_types::GUILD_VOICE, true) => tr!("Voice (mature)"),
        (channel_types::GUILD_VOICE, false) => tr!("Voice"),
        (channel_types::GUILD_STAGE_VOICE, true) => tr!("Stage (mature)"),
        (channel_types::GUILD_STAGE_VOICE, false) => tr!("Stage"),
        (channel_types::GUILD_CATEGORY, _) => tr!("Category"),
        (channel_types::GUILD_LINK, true) => tr!("Link (mature)"),
        (channel_types::GUILD_LINK, false) => tr!("Link"),
        (channel_types::GUILD_ANNOUNCEMENT, true) => tr!("Announcement (mature)"),
        (channel_types::GUILD_ANNOUNCEMENT, false) => tr!("Announcement"),
        (channel_types::ANNOUNCEMENT_THREAD | channel_types::PUBLIC_THREAD | channel_types::PRIVATE_THREAD, _) => tr!("Thread"),
        (channel_types::GUILD_FORUM, _) => tr!("Forum"),
        (channel_types::GUILD_MEDIA, _) => tr!("Media"),
        (_, true) => tr!("Text (mature)"),
        (_, false) => tr!("Text"),
    }
}

fn get_direct_message_display_name(channel: &Channel) -> Str {
    let recipient = channel.recipient_ids.first().and_then(|id| users().get_user(*id));
    recipient.map_or_else(|| tr!("Unknown user"), |user| get_nickname(&user, NameScope::NoGuild, Some(channel.id)))
}

fn get_group_dm_display_name(channel: &Channel) -> Str {
    match channel.name.as_ref().map(|name| name.trim()).filter(|name| !name.is_empty()) {
        Some(name) => name.to_owned().into(),
        None => channel_display_name().get_display_name(channel.id).unwrap_or_else(|| tr!("Unnamed group")),
    }
}

pub fn get_dm_display_name(channel: &Channel) -> Str {
    match channel.kind {
        channel_types::DM_PERSONAL_NOTES => tr!("Personal notes"),
        channel_types::DM => get_direct_message_display_name(channel),
        channel_types::GROUP_DM => get_group_dm_display_name(channel),
        _ => channel.name.clone().filter(|name| !name.is_empty()).unwrap_or_else(unknown_channel_descriptor),
    }
}

pub fn is_system_dm_channel(channel: &Channel) -> bool {
    channel.is_dm() && channel.recipient_ids.contains(&FLUXERBOT_ID)
}
