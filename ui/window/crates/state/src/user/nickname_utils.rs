// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/utils/NicknameUtils.ts

use crate::member::guild_member::GuildMember;
use crate::user::user::User;
use crate::{channels, guild_members, relationships};
use base::{Id, Str};

/// In which community a name is wanted. `None` of an `Option` is the source's `undefined`: that of the channel, or the one
/// on screen; `NoGuild` is its `null`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NameScope {
    #[default]
    Current,
    NoGuild,
    Guild(Id),
}

impl From<Option<Id>> for NameScope {
    fn from(guild: Option<Id>) -> Self {
        guild.map_or(NameScope::Current, NameScope::Guild)
    }
}

impl From<Id> for NameScope {
    fn from(guild: Id) -> Self {
        NameScope::Guild(guild)
    }
}

// WAITS for the stores of other helpers
fn should_truncate() -> bool {
    false
}
fn note_text(_text: &str) {}
fn product_name() -> Option<Str> {
    crate::runtime_config().get_snapshot_or_null().map(|snapshot| snapshot.app_public.branding.product_name.clone())
}
fn selected_guild_id() -> Option<Id> {
    None
}

fn is_fluxerbot(id: Id) -> bool {
    id == Id(0)
}

pub fn format_name_for_streamer_mode(name: &str) -> Str {
    if should_truncate() { truncate_streamer_mode_name(name) } else { name.to_string().into() }
}

pub fn format_tag_for_streamer_mode(tag: &str) -> Str {
    format_name_for_streamer_mode(tag)
}

pub fn format_user_tag_for_streamer_mode(user: &User) -> Str {
    format_tag_for_streamer_mode(&user.tag())
}

pub fn format_nickname_for_streamer_mode(nickname: &str) -> Str {
    let resolved = format_name_for_streamer_mode(nickname);
    note_text(&resolved);
    resolved
}

pub fn get_display_name(user: &User) -> Str {
    format_nickname_for_streamer_mode(&user.display_name())
}

/// The name of a person as everything on screen shows it.
pub fn get_nickname(user: &User, guild_id: impl Into<NameScope>, channel_id: Option<Id>) -> Str {
    if is_fluxerbot(user.id) {
        if let Some(name) = product_name().filter(|name| !name.is_empty()) {
            return format_nickname_for_streamer_mode(&name);
        }
    }
    format_nickname_for_streamer_mode(&get_untruncated_nickname(user, guild_id, channel_id))
}

fn truncate_streamer_mode_name(name: &str) -> Str {
    match name.trim().chars().next() {
        Some(first) => format!("{first}…").into(),
        None => "…".into(),
    }
}

fn resolve_relationship_nickname(user_id: Id) -> Option<Str> {
    relationships().get_relationship(user_id)?.nickname.clone().filter(|name| !name.is_empty())
}

fn own_name(user: &User) -> Str {
    let name = user.display_name();
    if name.is_empty() { user.id.to_string().into() } else { name }
}

pub fn get_untruncated_nickname(user: &User, guild_id: impl Into<NameScope>, channel_id: Option<Id>) -> Str {
    let general = || resolve_relationship_nickname(user.id).unwrap_or_else(|| own_name(user));
    let channel = channel_id.and_then(|id| channels().get_channel(id));
    let guild = match guild_id.into() {
        NameScope::NoGuild => None,
        NameScope::Guild(id) => Some(id),
        NameScope::Current => match channel.as_ref().and_then(|channel| channel.guild_id) {
            Some(id) => Some(id),
            None if channel_id.is_none() => selected_guild_id(),
            None => None,
        },
    };
    let here = match (guild, &channel) {
        (Some(guild), _) => guild_members().get_member(guild, user.id).and_then(|member| member.nick.clone()),
        (None, Some(channel)) => channel.nicks.get(&user.id).cloned(),
        _ => None,
    };
    here.filter(|name| !name.is_empty()).unwrap_or_else(general)
}

pub fn get_untruncated_guild_member_nickname(member: &GuildMember) -> Str {
    resolve_relationship_nickname(member.user.id)
        .or_else(|| member.nick.clone().filter(|nick| !nick.is_empty()))
        .unwrap_or_else(|| own_name(&member.user))
}

pub fn get_guild_member_nickname(member: &GuildMember) -> Str {
    format_name_for_streamer_mode(&get_untruncated_guild_member_nickname(member))
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::wire;

    #[test]
    fn whose_name_wins() {
        let user = User::new(&serde_json::from_str::<wire::User>(r#"{"id":"41","username":"u","global_name":"Global"}"#).unwrap());
        assert_eq!(get_nickname(&user, None, None), "Global");
        relationships().update_relationship(&serde_json::from_str(r#"{"id":"41","type":1,"nickname":"Friend"}"#).unwrap());
        assert_eq!(get_nickname(&user, NameScope::NoGuild, None), "Friend");
        let member: wire::Member = serde_json::from_str(r#"{"user":{"id":"41","username":"u"},"nick":"Here"}"#).unwrap();
        assert_eq!(get_guild_member_nickname(&GuildMember::new(Id(1), &member)), "Friend", "in the member list the friend's name wins");
        relationships().remove_relationship(Id(41));
        assert_eq!(get_guild_member_nickname(&GuildMember::new(Id(1), &member)), "Here");
        assert_eq!((truncate_streamer_mode_name(" 👍a"), truncate_streamer_mode_name(" ")), ("👍…".into(), "…".into()));
    }
}
