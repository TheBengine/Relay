// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stages, invites, saved media, voice regions, passkeys and connected accounts.

use super::{wire, Channel, Field, Guild, User, VoiceState, When};
use crate::Id;
use std::collections::BTreeMap;
use view::Str;

wire! {
    pub struct StageInstance {
        id: Id,
        guild_id: Id,
        channel_id: Id,
        topic: Str,
        privacy_level: u32,
        discoverable_disabled: Field<bool>,
        guild_scheduled_event_id: Field<Id>,
    }

    pub struct StageCounts {
        /// Not in the lists that belong to a community.
        guild_id: Field<Id>,
        channel_id: Id,
        listener_count: u32,
        speaker_count: u32,
        request_count: u32,
        video_enabled: Field<bool>,
    }

    pub struct StageAudienceRow {
        user_id: Id,
        connection_id: Str,
        suppress: bool,
        request_to_speak_timestamp: Field<When>,
        moderator: Field<bool>,
        /// Without an id: that is `user_id`.
        user: Field<StageAudienceUser>,
        nick: Field<Str>,
        avatar: Field<Str>,
    }

    pub struct StageAudienceUser {
        username: Field<Str>,
        discriminator: Field<Str>,
        global_name: Field<Str>,
        avatar: Field<Str>,
        avatar_color: Field<u32>,
        bot: Field<bool>,
        flags: Field<u64>,
    }

    /// To a community or to a group conversation (`type` 1, without `guild`).
    pub struct Invite {
        code: Str,
        #[serde(rename = "type")]
        r#type: u32,
        inviter: Field<User>,
        expires_at: Field<When>,
        temporary: Field<bool>,
        guild: Field<Guild>,
        channel: Field<Channel>,
        member_count: Field<u32>,
        presence_count: Field<u32>,
        uses: Field<u32>,
        max_uses: Field<u32>,
        max_age: Field<u32>,
        created_at: Field<When>,
    }

    /// Saved media.
    pub struct FavoriteMeme {
        id: Id,
        user_id: Id,
        name: Str,
        alt_text: Field<Str>,
        tags: Vec<Str>,
        attachment_id: Field<Id>,
        filename: Str,
        content_type: Str,
        content_hash: Field<Str>,
        size: u64,
        width: Field<u32>,
        height: Field<u32>,
        duration: Field<f64>,
        is_gifv: bool,
        url: Str,
        gif_slug: Field<Str>,
        gif_provider: Field<Str>,
        media: Field<BTreeMap<String, GifFormat>>,
        placeholder: Field<Str>,
    }

    pub struct GifFormat {
        src: Str,
        proxy_src: Str,
        width: u32,
        height: u32,
    }

    pub struct RtcRegion {
        id: Str,
        name: Str,
        emoji: Str,
    }

    pub struct WebAuthnCredential {
        id: Str,
        name: Str,
        created_at: When,
        last_used_at: Field<When>,
        rp_id: Str,
    }

    /// An account elsewhere that a person shows on their profile.
    pub struct Connection {
        id: Str,
        #[serde(rename = "type")]
        r#type: Str,
        name: Str,
        verified: bool,
        visibility_flags: u32,
        sort_order: i32,
        provider_id: Field<Str>,
        url: Field<Str>,
    }

    /// `CALL_CREATE` and `CALL_UPDATE`.
    pub struct Call {
        /// The conversation.
        channel_id: Id,
        message_id: Field<Id>,
        region: Field<Str>,
        voice_states: Field<Vec<VoiceState>>,
        ringing: Field<Vec<Id>>,
    }
}
