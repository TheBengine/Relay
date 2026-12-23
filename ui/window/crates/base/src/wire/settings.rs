// SPDX-License-Identifier: AGPL-3.0-or-later

use super::{wire, CustomStatus, Field, MuteConfig, When};
use crate::Id;
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;
use view::Str;

wire! {
    pub struct GuildFolder {
        /// -1: not in a folder.
        id: Field<i64>,
        name: Field<Str>,
        color: Field<u32>,
        flags: Field<u32>,
        icon: Field<Str>,
        guild_ids: Vec<Id>,
    }

    pub struct UserSettings {
        status: Field<Str>,
        status_resets_at: Field<When>,
        status_resets_to: Field<Str>,
        theme: Field<Str>,
        locale: Field<Str>,
        regional_format: Field<Str>,
        restricted_guilds: Field<Vec<Id>>,
        bot_restricted_guilds: Field<Vec<Id>>,
        default_guilds_restricted: Field<bool>,
        bot_default_guilds_restricted: Field<bool>,
        inline_attachment_media: Field<bool>,
        inline_embed_media: Field<bool>,
        gif_auto_play: Field<bool>,
        render_embeds: Field<bool>,
        render_reactions: Field<bool>,
        animate_emoji: Field<bool>,
        animate_stickers: Field<u32>,
        render_spoilers: Field<u32>,
        message_display_compact: Field<bool>,
        friend_source_flags: Field<u32>,
        incoming_call_flags: Field<u32>,
        group_dm_add_permission_flags: Field<u32>,
        guild_folders: Field<Vec<GuildFolder>>,
        custom_status: Field<CustomStatus>,
        afk_timeout: Field<u32>,
        time_format: Field<u32>,
        timestamp_format: Field<u32>,
        developer_mode: Field<bool>,
        trusted_domains: Field<Vec<Str>>,
        default_hide_muted_channels: Field<bool>,
        sensitive_content_friend_dm_filter: Field<u32>,
        sensitive_content_non_friend_dm_filter: Field<u32>,
        sensitive_content_guild_filter: Field<u32>,
        allow_mature_content_on_ios: Field<bool>,
        staff_dm_access_user_ids: Field<Vec<Id>>,
        /// Protobuf in base64; empty when nothing was synced yet.
        synced_preferences: Field<Str>,
        profile_privacy: Field<u32>,
        default_share_voice_activity: Field<bool>,
        privacy_setup_version: Field<u32>,
        privacy_setup_completed_at: Field<When>,
    }

    pub struct ChannelOverride {
        channel_id: Field<Id>,
        collapsed: Field<bool>,
        message_notifications: Field<u32>,
        muted: Field<bool>,
        mute_config: Field<MuteConfig>,
        unread_badges: Field<u32>,
        flags: Field<u32>,
    }

    pub struct UserGuildSettings {
        /// `None` (null) for direct messages.
        guild_id: Field<Id>,
        suppress_everyone: Field<bool>,
        suppress_roles: Field<bool>,
        mute_scheduled_events: Field<bool>,
        mobile_push: Field<bool>,
        muted: Field<bool>,
        message_notifications: Field<u32>,
        channel_overrides: Field<ChannelOverrides>,
        mute_config: Field<MuteConfig>,
        version: Field<i64>,
        hide_muted_channels: Field<bool>,
        unread_badges: Field<u32>,
    }

    pub struct ReadState {
        /// The channel.
        id: Id,
        mention_count: Field<u32>,
        last_message_id: Field<Id>,
        last_pin_timestamp: Field<When>,
        version: Field<Str>,
    }
}

/// By channel. The server writes a list or an object.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(transparent)]
pub struct ChannelOverrides(pub BTreeMap<Id, ChannelOverride>);

impl<'de> Deserialize<'de> for ChannelOverrides {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Either {
            List(Vec<ChannelOverride>),
            Named(BTreeMap<Id, ChannelOverride>),
        }
        Ok(Self(match Either::deserialize(from)? {
            Either::List(list) => list
                .into_iter()
                .filter_map(|one| Some((one.channel_id.cloned()?, one)))
                .collect(),
            Either::Named(map) => map,
        }))
    }
}
