// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a person's profile shows, badges and the recovery kit.

use super::{wire, Connection, Field, Member, User, When};
use crate::Id;
use view::Str;

wire! {
    /// The answer of `/users/:id/profile`; in part where a profile is updated.
    pub struct ProfileWire {
        user: Field<User>,
        user_profile: Field<UserProfile>,
        guild_member_profile: Field<UserProfile>,
        /// Minutes.
        timezone_offset: Field<i32>,
        guild_member: Field<Member>,
        profile_badges: Field<Vec<ProfileBadgeResponse>>,
        hidden_profile_badge_count: Field<u32>,
        mutual_friends: Field<Vec<User>>,
        mutual_guilds: Field<Vec<ProfileMutualGuild>>,
        connected_accounts: Field<Vec<Connection>>,
        profile_limited: Field<bool>,
    }

    pub struct UserProfile {
        bio: Option<Str>,
        pronouns: Option<Str>,
        banner: Option<Str>,
        banner_color: Option<u32>,
        accent_color: Option<u32>,
    }

    pub struct ProfileMutualGuild {
        id: Id,
        nick: Option<Str>,
    }

    pub struct ProfileBadgeResponse {
        /// `kind`, or `custom:{id}`.
        key: Str,
        kind: Str,
        label: Str,
        asset: Option<Str>,
        asset_url: Option<Str>,
        small_asset: Field<Str>,
        /// Width by height; `None` for square ones.
        aspect_ratio: Option<f64>,
        caption: Option<Str>,
        href: Option<Str>,
        count: Field<u32>,
        accessible_label: Field<Str>,
        details: Field<ProfileBadgeDetails>,
        quote: Field<Str>,
        /// Only for the own badges (`OwnProfileBadgeResponse`).
        hidden: Field<bool>,
    }

    pub struct ProfileBadgeDetails {
        title: Str,
        lines: Vec<Str>,
    }

    pub struct ProfileBadgePreviewRequest {
        hidden_profile_badges: Field<Vec<Str>>,
    }

    pub struct ProfileBadgePreviewResponse {
        profile_badges: Vec<ProfileBadgeResponse>,
        own_badges: Vec<ProfileBadgeResponse>,
    }

    pub struct RecoveryKitStatusResponse {
        has_recovery_kit: bool,
        created_at: Field<When>,
    }

    pub struct RecoveryKitCreateResponse {
        recovery_key: Str,
        created_at: When,
    }
}
