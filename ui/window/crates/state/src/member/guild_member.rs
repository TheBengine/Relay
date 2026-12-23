// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/models/GuildMember.ts

use crate::guild::guild_role::GuildRole;
use crate::theme::color_utils::int2rgb;
use crate::user::user::User;
use crate::{guilds, users};
use base::constants::guild_constants::guild_member_profile_flags;
use base::wire::{self, Field, When};
use base::{Id, Str};
use std::rc::Rc;

/// A person as a member of one community.
#[derive(Clone, Debug, PartialEq)]
pub struct GuildMember {
    pub guild_id: Id,
    pub user: Rc<User>,
    pub nick: Option<Str>,
    pub avatar: Option<Str>,
    pub banner: Option<Str>,
    pub accent_color: Option<u32>,
    pub roles: Vec<Id>,
    pub joined_at: f64,
    pub mute: bool,
    pub deaf: bool,
    pub communication_disabled_until: Option<f64>,
    pub profile_flags: u32,
    pub mention_flags: u32,
}

impl GuildMember {
    /// Makes the person known to [`users`] if they are not yet.
    pub fn new(guild_id: Id, member: &wire::Member) -> Self {
        Self::with_user_cached(guild_id, member, true)
    }

    pub fn with_user_cached(guild_id: Id, member: &wire::Member, cache_user: bool) -> Self {
        let wired = member.user.cloned().unwrap_or_default();
        let user = users().get_user(wired.id).unwrap_or_else(|| {
            if cache_user {
                users().cache_users([&wired]);
            }
            Rc::new(User::new(&wired))
        });
        let mut roles = member.roles.cloned().unwrap_or_default();
        let mut seen = rustc_hash::FxHashSet::default();
        roles.retain(|role| seen.insert(*role));
        Self {
            guild_id,
            user,
            nick: member.nick.cloned(),
            avatar: member.avatar.cloned(),
            banner: member.banner.cloned(),
            accent_color: member.accent_color.cloned(),
            roles,
            joined_at: member.joined_at.value().map_or(f64::NAN, |at| at.ms()),
            mute: member.mute.or(false),
            deaf: member.deaf.or(false),
            communication_disabled_until: member.communication_disabled_until.value().map(|at| at.ms()),
            profile_flags: member.profile_flags.or(0),
            mention_flags: member.mention_flags.or(0),
        }
    }

    /// Whether the server says nothing new; the person themself is not compared.
    pub fn matches(&self, member: &wire::Member) -> bool {
        let roles = member.roles.value().map_or(&[][..], |roles| roles);
        member.joined_at.value().is_some_and(|at| at.ms() == self.joined_at)
            && self.nick == member.nick.cloned()
            && self.avatar == member.avatar.cloned()
            && self.banner == member.banner.cloned()
            && self.accent_color == member.accent_color.cloned()
            && self.mute == member.mute.or(false)
            && self.deaf == member.deaf.or(false)
            && self.profile_flags == member.profile_flags.or(0)
            && self.mention_flags == member.mention_flags.or(0)
            && self.communication_disabled_until == member.communication_disabled_until.value().map(|at| at.ms())
            && self.roles.len() == roles.len()
            && roles.iter().all(|role| self.roles.contains(role))
    }

    pub fn has_role(&self, role: Id) -> bool {
        self.roles.contains(&role)
    }

    pub fn is_avatar_unset(&self) -> bool {
        self.profile_flags & guild_member_profile_flags::AVATAR_UNSET != 0
    }

    pub fn is_banner_unset(&self) -> bool {
        self.profile_flags & guild_member_profile_flags::BANNER_UNSET != 0
    }

    /// Their roles, the highest first.
    pub fn display_roles(&self) -> Vec<Rc<GuildRole>> {
        let Some(guild) = guilds().get_guild(self.guild_id) else { return Vec::new() };
        let mut roles: Vec<_> = self.roles.iter().filter_map(|role| guild.role(*role)).collect();
        roles.sort_by(|a, b| b.position.cmp(&a.position).then(a.id.cmp(&b.id)));
        roles
    }

    pub fn icon_role(&self) -> Option<Rc<GuildRole>> {
        self.display_roles().into_iter().find(|role| role.icon.is_some() || role.unicode_emoji.is_some())
    }

    /// The colour of their name, `rgb(1, 2, 3)`.
    pub fn color_string(&self) -> Option<Str> {
        if let Some(role) = self.display_roles().iter().find(|role| role.color != 0) {
            return Some(int2rgb(role.color));
        }
        let everyone = guilds().get_guild(self.guild_id)?.role(self.guild_id)?;
        (everyone.color != 0).then(|| int2rgb(everyone.color))
    }

    pub fn is_current_user(&self) -> bool {
        Some(self.user.id) == users().current_user_id()
    }

    pub fn is_timed_out(&self) -> bool {
        self.communication_disabled_until.is_some_and(|until| until > base::time::now())
    }

    pub fn to_wire(&self) -> wire::Member {
        wire::Member {
            user: Field::Is(self.user.to_wire()),
            nick: self.nick.clone().into(),
            avatar: self.avatar.clone().into(),
            banner: self.banner.clone().into(),
            accent_color: self.accent_color.into(),
            roles: Field::Is(self.roles.clone()),
            joined_at: Field::Is(When::from_ms(self.joined_at)),
            mute: Field::Is(self.mute),
            deaf: Field::Is(self.deaf),
            communication_disabled_until: self.communication_disabled_until.map(When::from_ms).into(),
            profile_flags: Field::Is(self.profile_flags),
            mention_flags: Field::Is(self.mention_flags),
            ..Default::default()
        }
    }
}
