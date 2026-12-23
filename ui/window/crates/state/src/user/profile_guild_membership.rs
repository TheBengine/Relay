// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/utils/ProfileGuildMembership.ts

use crate::guild::guild::Guild;
use crate::guild::guild_role::GuildRole;
use crate::member::guild_member::GuildMember;
use crate::user::nickname_utils::{format_name_for_streamer_mode, get_nickname, NameScope};
use crate::user::profile::Profile;
use crate::user::profile_display_utils::ProfileDisplayContext;
use crate::user::user::User;
use crate::{guild_members, guilds};
use base::wire::UserProfile;
use base::{Id, Str};
use std::rc::Rc;

/// What a person is in the community where their profile is looked at.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum ProfileGuildMembership {
    #[default]
    Global,
    GuildUnavailable { guild_id: Id, guild: Option<Rc<Guild>> },
    GuildMember { guild_id: Id, guild: Option<Rc<Guild>>, member: Rc<GuildMember>, roles: Rc<[Rc<GuildRole>]> },
}

impl ProfileGuildMembership {
    pub fn guild_id(&self) -> Option<Id> {
        match self {
            Self::Global => None,
            Self::GuildUnavailable { guild_id, .. } | Self::GuildMember { guild_id, .. } => Some(*guild_id),
        }
    }

    pub fn guild(&self) -> Option<Rc<Guild>> {
        match self {
            Self::Global => None,
            Self::GuildUnavailable { guild, .. } | Self::GuildMember { guild, .. } => guild.clone(),
        }
    }

    pub fn member(&self) -> Option<Rc<GuildMember>> {
        match self {
            Self::GuildMember { member, .. } => Some(member.clone()),
            _ => None,
        }
    }

    pub fn roles(&self) -> Rc<[Rc<GuildRole>]> {
        match self {
            Self::GuildMember { roles, .. } => roles.clone(),
            _ => Rc::default(),
        }
    }
}

/// `allow_store_fallback`: without a profile the community `fallback_guild_id` counts, and the member as the lists know them.
pub fn resolve_profile_guild_membership(
    profile: Option<&Profile>,
    fallback_guild_id: Option<Id>,
    user_id: Option<Id>,
    allow_store_fallback: bool,
) -> ProfileGuildMembership {
    let profile_guild_id = profile.and_then(|profile| profile.guild_id);
    let Some(guild_id) = profile_guild_id.or(fallback_guild_id.filter(|_| allow_store_fallback)) else {
        return ProfileGuildMembership::Global;
    };
    let from_store = user_id.filter(|_| allow_store_fallback).and_then(|user| guild_members().get_member(guild_id, user));
    let member = from_store.or_else(|| profile.filter(|_| profile_guild_id == Some(guild_id)).and_then(Profile::guild_member));
    let guild = guilds().get_guild(guild_id);
    match member {
        None => ProfileGuildMembership::GuildUnavailable { guild_id, guild },
        Some(member) => {
            let roles = member.display_roles().into();
            ProfileGuildMembership::GuildMember { guild_id, guild, member, roles }
        }
    }
}

pub fn get_profile_membership_display_name(user: &User, membership: &ProfileGuildMembership, fallback_guild_id: Option<Id>) -> Str {
    match membership {
        ProfileGuildMembership::GuildMember { member, .. } => {
            format_name_for_streamer_mode(&member.nick.clone().unwrap_or_else(|| user.display_name()))
        }
        _ => get_nickname(user, fallback_guild_id.map_or(NameScope::NoGuild, NameScope::Guild), None),
    }
}

pub fn to_profile_display_context(
    user: Rc<User>,
    profile: Option<Rc<Profile>>,
    membership: &ProfileGuildMembership,
    guild_member_profile: Option<UserProfile>,
) -> ProfileDisplayContext {
    let member = membership.member();
    ProfileDisplayContext {
        user,
        profile,
        guild_id: membership.guild_id().filter(|_| member.is_some()),
        guild_member_profile: guild_member_profile.filter(|_| member.is_some()),
        guild_member: member,
    }
}
