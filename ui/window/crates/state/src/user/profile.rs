// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/models/Profile.ts

use crate::guild::guild::Guild;
use crate::member::guild_member::GuildMember;
use crate::{guild_members, guilds, users};
use base::wire::{self, Connection, Field, ProfileBadgeResponse, ProfileMutualGuild, ProfileWire, UserProfile};
use base::Id;
use std::rc::Rc;

/// What a person's profile shows, everywhere or in one community.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub user_id: Id,
    pub guild_id: Option<Id>,
    pub user_profile: UserProfile,
    pub guild_member_profile: Option<UserProfile>,
    /// Minutes.
    pub timezone_offset: Option<i32>,
    pub profile_badges: Rc<[ProfileBadgeResponse]>,
    pub hidden_profile_badge_count: u32,
    pub mutual_friends: Option<Rc<[wire::User]>>,
    pub mutual_guilds: Option<Rc<[ProfileMutualGuild]>>,
    pub connected_accounts: Option<Rc<[Connection]>>,
    pub profile_limited: bool,
    embedded_guild_member: Option<Rc<GuildMember>>,
}

impl Profile {
    pub fn new(profile: &ProfileWire, guild_id: Option<Id>) -> Self {
        let member = guild_id.zip(profile.guild_member.value());
        Self {
            user_id: profile.user.value().map_or(Id(0), |user| user.id),
            guild_id,
            user_profile: profile.user_profile.or(UserProfile::default()),
            guild_member_profile: profile.guild_member_profile.cloned(),
            timezone_offset: profile.timezone_offset.cloned(),
            profile_badges: profile.profile_badges.value().map(|badges| badges.as_slice().into()).unwrap_or_default(),
            hidden_profile_badge_count: profile.hidden_profile_badge_count.or(0),
            mutual_friends: profile.mutual_friends.value().map(|friends| friends.as_slice().into()),
            mutual_guilds: profile.mutual_guilds.value().map(|guilds| guilds.as_slice().into()),
            connected_accounts: profile.connected_accounts.value().map(|accounts| accounts.as_slice().into()),
            profile_limited: profile.profile_limited.or(false),
            embedded_guild_member: member.map(|(guild, member)| Rc::new(GuildMember::with_user_cached(guild, member, false))),
        }
    }

    pub fn with_updates(&self, updates: &ProfileWire) -> Self {
        fn list<T: Clone>(new: &Field<Vec<T>>, old: &Option<Rc<[T]>>) -> Option<Rc<[T]>> {
            new.value().map(|new| new.as_slice().into()).or_else(|| old.clone())
        }
        let member = match (&updates.guild_member, self.guild_id) {
            (Field::Absent, _) => self.embedded_guild_member.clone(),
            (Field::Is(member), Some(guild)) => Some(Rc::new(GuildMember::with_user_cached(guild, member, false))),
            _ => None,
        };
        Self {
            user_id: updates.user.value().map_or(self.user_id, |user| user.id),
            guild_id: self.guild_id,
            user_profile: updates.user_profile.or(self.user_profile.clone()),
            guild_member_profile: updates.guild_member_profile.over(self.guild_member_profile.clone()),
            timezone_offset: updates.timezone_offset.over(self.timezone_offset),
            profile_badges: updates.profile_badges.value().map_or_else(|| self.profile_badges.clone(), |new| new.as_slice().into()),
            hidden_profile_badge_count: updates.hidden_profile_badge_count.or(self.hidden_profile_badge_count),
            mutual_friends: list(&updates.mutual_friends, &self.mutual_friends),
            mutual_guilds: list(&updates.mutual_guilds, &self.mutual_guilds),
            connected_accounts: list(&updates.connected_accounts, &self.connected_accounts),
            profile_limited: updates.profile_limited.over(Some(self.profile_limited)).unwrap_or(false),
            embedded_guild_member: member,
        }
    }

    pub fn with_guild_id(&self, guild_id: Option<Id>) -> Self {
        Self::new(&self.to_wire(), guild_id)
    }

    pub fn guild(&self) -> Option<Rc<Guild>> {
        guilds().get_guild(self.guild_id?)
    }

    pub fn guild_member(&self) -> Option<Rc<GuildMember>> {
        guild_members().get_member(self.guild_id?, self.user_id).or_else(|| self.embedded_guild_member.clone())
    }

    pub fn get_guild_member_profile(&self) -> Option<&UserProfile> {
        self.guild_member_profile.as_ref()
    }

    /// The community's own values, and the person's general ones where it has none.
    pub fn get_effective_profile(&self) -> UserProfile {
        let own = &self.user_profile;
        let Some(here) = &self.guild_member_profile else {
            return own.clone();
        };
        let no_banner = self.guild_member().is_some_and(|member| member.is_banner_unset());
        UserProfile {
            bio: here.bio.clone().or_else(|| own.bio.clone()),
            banner: if no_banner { None } else { here.banner.clone().or_else(|| own.banner.clone()) },
            banner_color: if no_banner { None } else { here.banner_color.or(own.banner_color) },
            pronouns: here.pronouns.clone().or_else(|| own.pronouns.clone()),
            accent_color: here.accent_color.or(own.accent_color),
        }
    }

    /// `toJSON` of the source.
    pub fn to_wire(&self) -> ProfileWire {
        fn list<T: Clone>(list: &Option<Rc<[T]>>) -> Field<Vec<T>> {
            list.as_ref().map_or(Field::Absent, |list| Field::Is(list.to_vec()))
        }
        let user = users().get_user(self.user_id).map(|user| user.to_wire());
        ProfileWire {
            user: Field::Is(user.unwrap_or_else(|| wire::User { id: self.user_id, ..Default::default() })),
            user_profile: Field::Is(self.user_profile.clone()),
            guild_member_profile: self.guild_member_profile.clone().map_or(Field::Absent, Field::Is),
            timezone_offset: self.timezone_offset.map_or(Field::Null, Field::Is),
            guild_member: self.embedded_guild_member.as_ref().map_or(Field::Absent, |member| Field::Is(member.to_wire())),
            profile_badges: Field::Is(self.profile_badges.to_vec()),
            hidden_profile_badge_count: Field::Is(self.hidden_profile_badge_count),
            mutual_friends: list(&self.mutual_friends),
            mutual_guilds: list(&self.mutual_guilds),
            connected_accounts: list(&self.connected_accounts),
            profile_limited: if self.profile_limited { Field::Is(true) } else { Field::Absent },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_community_may_have_its_own_banner_or_none() {
        let read = |text: &str| -> ProfileWire { serde_json::from_str(text).unwrap() };
        let wire = read(
            r#"{"user":{"id":"5","username":"a"},"user_profile":{"bio":"b","banner":"x","pronouns":null,"accent_color":3},"timezone_offset":60,
            "guild_member_profile":{"bio":null,"banner":null,"pronouns":"p"},"guild_member":{"user":{"id":"5","username":"a"},"roles":[],"profile_flags":2}}"#,
        );
        let mut profile = Profile::new(&wire, Some(Id(1)));
        let shown = profile.get_effective_profile();
        assert_eq!((shown.bio.as_deref(), shown.pronouns.as_deref(), shown.accent_color), (Some("b"), Some("p"), Some(3)));
        let unset = profile.guild_member().unwrap().is_banner_unset();
        assert_eq!(shown.banner.is_none(), unset);
        profile.guild_member_profile = None;
        assert_eq!(profile.get_effective_profile().banner.as_deref(), Some("x"));
        let changed = profile.with_updates(&read(r#"{"timezone_offset":null,"profile_limited":true}"#));
        assert_eq!((changed.timezone_offset, changed.profile_limited, &changed.user_profile), (None, true, &profile.user_profile));
        assert!(changed.with_guild_id(None).guild_member().is_none());
    }
}
