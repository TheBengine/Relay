// SPDX-License-Identifier: AGPL-3.0-or-later

use super::{wire, Channel, Field, Member, Presence, StageCounts, StageInstance, User, VoiceState, When};
use crate::{Id, Permissions};
use view::Str;

wire! {
    pub struct Role {
        id: Id,
        name: Field<Str>,
        color: Field<u32>,
        position: Field<i32>,
        hoist_position: Field<i32>,
        permissions: Field<Permissions>,
        hoist: Field<bool>,
        mentionable: Field<bool>,
        icon: Field<Str>,
        unicode_emoji: Field<Str>,
    }

    pub struct Emoji {
        id: Id,
        name: Str,
        animated: bool,
        nsfw: Field<bool>,
        user: Field<User>,
    }

    pub struct Sticker {
        id: Id,
        name: Str,
        description: Field<Str>,
        tags: Field<Vec<Str>>,
        animated: bool,
        nsfw: Field<bool>,
        user: Field<User>,
    }

    pub struct SelfAssignableRole {
        id: Id,
        description: Field<Str>,
    }

    pub struct SelfAssignableRoleSection {
        id: Str,
        content: Str,
        roles: Vec<SelfAssignableRole>,
        max_roles: Field<u32>,
        required_role_ids: Field<Vec<Id>>,
    }

    /// The community's own fields, as in `properties`, `GUILD_UPDATE` and the REST answers.
    pub struct Guild {
        id: Id,
        name: Field<Str>,
        icon: Field<Str>,
        banner: Field<Str>,
        banner_width: Field<u32>,
        banner_height: Field<u32>,
        splash: Field<Str>,
        splash_width: Field<u32>,
        splash_height: Field<u32>,
        splash_card_alignment: Field<u32>,
        embed_splash: Field<Str>,
        embed_splash_width: Field<u32>,
        embed_splash_height: Field<u32>,
        vanity_url_code: Field<Str>,
        owner_id: Field<Id>,
        system_channel_id: Field<Id>,
        system_channel_flags: Field<u32>,
        rules_channel_id: Field<Id>,
        afk_channel_id: Field<Id>,
        afk_timeout: Field<u32>,
        max_stage_video_channel_users: Field<u32>,
        features: Field<Vec<Str>>,
        badge_ids: Field<Vec<Str>>,
        verification_level: Field<u32>,
        mfa_level: Field<u32>,
        nsfw_level: Field<u32>,
        nsfw: Field<bool>,
        content_warning_level: Field<u32>,
        content_warning_text: Field<Str>,
        explicit_content_filter: Field<u32>,
        default_message_notifications: Field<u32>,
        disabled_operations: Field<u32>,
        message_history_cutoff: Field<When>,
        self_assignable_role_sections: Field<Vec<SelfAssignableRoleSection>>,
        joined_at: Field<When>,
        unavailable: Field<bool>,
        visiting: Field<bool>,
        unavailable_hidden: Field<bool>,
        member_count: Field<u32>,
        online_count: Field<u32>,
        approximate_member_count: Field<u32>,
        approximate_presence_count: Field<u32>,
        roles: Field<Vec<Role>>,
        emojis: Field<Vec<Emoji>>,
        stickers: Field<Vec<Sticker>>,
        channels: Field<Vec<Channel>>,
        /// Relay's own: the text and colour of the community's page.
        relay_description: Field<Str>,
        relay_accent: Field<serde_json::Value>,
    }

    /// A whole community, as in `READY`, `GUILD_CREATE` and `GUILD_SYNC`.
    pub struct GuildReady {
        id: Id,
        properties: Guild,
        channels: Field<Vec<Channel>>,
        threads: Field<Vec<Channel>>,
        emojis: Field<Vec<Emoji>>,
        stickers: Field<Vec<Sticker>>,
        members: Field<Vec<Member>>,
        member_count: Field<u32>,
        online_count: Field<u32>,
        presences: Field<Vec<Presence>>,
        voice_states: Field<Vec<VoiceState>>,
        stage_instances: Field<Vec<StageInstance>>,
        stage_counts: Field<Vec<StageCounts>>,
        roles: Field<Vec<Role>>,
        joined_at: Field<When>,
        unavailable: Field<bool>,
        visiting: Field<bool>,
        unavailable_hidden: Field<bool>,
        degraded: Field<bool>,
    }
}
