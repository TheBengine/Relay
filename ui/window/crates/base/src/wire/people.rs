// SPDX-License-Identifier: AGPL-3.0-or-later

use super::{wire, Field, When};
use crate::Id;
use view::Str;

wire! {
    /// `UserPartial` and, for the own account, `UserPrivate`. Premium and gifts are left out.
    pub struct User {
        id: Id,
        username: Field<Str>,
        discriminator: Field<Str>,
        global_name: Field<Str>,
        avatar: Field<Str>,
        avatar_color: Field<u32>,
        bot: Field<bool>,
        system: Field<bool>,
        flags: Field<u64>,
        mention_flags: Field<u32>,
        is_staff: Field<bool>,
        acls: Field<Vec<Str>>,
        email: Field<Str>,
        email_bounced: Field<bool>,
        account_limited: Field<bool>,
        bio: Field<Str>,
        banner: Field<Str>,
        banner_color: Field<u32>,
        pronouns: Field<Str>,
        accent_color: Field<u32>,
        timezone: Field<Str>,
        timezone_privacy_flags: Field<u32>,
        mfa_enabled: Field<bool>,
        authenticator_types: Field<Vec<u32>>,
        verified: Field<bool>,
        premium_type: Field<u32>,
        premium_since: Field<When>,
        premium_until: Field<When>,
        hidden_profile_badges: Field<Vec<Str>>,
        password_last_changed_at: Field<When>,
        last_voice_activity_sharing_change_at: Field<When>,
        nsfw_allowed: Field<bool>,
        pending_bulk_message_deletion: Field<PendingBulkMessageDeletion>,
        mature_content_unlocked: Field<bool>,
        terms_agreed_at: Field<When>,
        privacy_agreed_at: Field<When>,
        traits: Field<Vec<Str>>,
        required_actions: Field<Vec<Str>>,
        claimed: Field<bool>,
        account_tier: Field<Str>,
        verification_need: Field<Str>,
        has_password: Field<bool>,
        date_of_birth_required: Field<bool>,
        date_of_birth_skippable: Field<bool>,
        has_age_range: Field<bool>,
        profile_restricted: Field<bool>,
        /// Only in `mentions` of a message.
        member: Field<Box<Member>>,
    }

    pub struct PendingBulkMessageDeletion {
        scheduled_at: When,
        channel_count: u32,
        message_count: u32,
    }

    /// `GuildMemberData`; without `user` where the user stands beside it.
    pub struct Member {
        user: Field<User>,
        nick: Field<Str>,
        avatar: Field<Str>,
        banner: Field<Str>,
        accent_color: Field<u32>,
        roles: Field<Vec<Id>>,
        joined_at: Field<When>,
        mute: Field<bool>,
        deaf: Field<bool>,
        communication_disabled_until: Field<When>,
        profile_flags: Field<u32>,
        mention_flags: Field<u32>,
        /// Only in the rows of `GUILD_MEMBER_LIST_UPDATE` and `GUILD_MEMBERS_CHUNK`.
        presence: Field<Presence>,
    }

    pub struct CustomStatus {
        text: Field<Str>,
        expires_at: Field<When>,
        emoji_id: Field<Id>,
        emoji_name: Field<Str>,
        emoji_animated: Field<bool>,
    }

    pub struct Presence {
        guild_id: Field<Id>,
        user: Field<User>,
        status: Field<Str>,
        /// Only sent: when this window became idle, 0 while it is not.
        since: Field<u64>,
        afk: Field<bool>,
        mobile: Field<bool>,
        custom_status: Field<CustomStatus>,
    }

    pub struct VoiceState {
        guild_id: Field<Id>,
        channel_id: Field<Id>,
        user_id: Id,
        connection_id: Field<Str>,
        session_id: Field<Str>,
        is_mobile: Field<bool>,
        mute: Field<bool>,
        deaf: Field<bool>,
        self_mute: Field<bool>,
        self_deaf: Field<bool>,
        self_video: Field<bool>,
        self_stream: Field<bool>,
        viewer_stream_keys: Field<Vec<Str>>,
        suppress: Field<bool>,
        request_to_speak_timestamp: Field<When>,
        member: Field<Member>,
        e2ee_capable: Field<bool>,
        p2p: Field<bool>,
        version: Field<f64>,
    }

    pub struct Relationship {
        id: Id,
        #[serde(rename = "type")]
        r#type: Field<u32>,
        user: Field<User>,
        since: Field<When>,
        nickname: Field<Str>,
        share_voice_activity: Field<bool>,
        friend_shares_voice_activity: Field<bool>,
    }
}
