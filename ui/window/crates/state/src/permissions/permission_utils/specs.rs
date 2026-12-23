// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/permissions/utils/PermissionUtils.ts and relay/guild_admin/RelayGuildAdmin.ts

//! The lists of permissions that the editors of roles and channels show.

use crate::permissions::permission_label_descriptors::{
    format_permission_category_label, get_permission_description_descriptor, get_permission_title_descriptor, PermissionCategory,
    PermissionScope,
};
use base::constants::channel_constants::channel_types;
use base::constants::thread_constants::THREAD_ONLY_CHANNEL_TYPES;
use base::{tr, Permissions as P, Str};

#[derive(Clone, Debug, PartialEq)]
pub struct PermissionEntry {
    pub title: Str,
    pub description: Option<Str>,
    pub flag: P,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PermissionSpec {
    pub title: Str,
    pub permissions: Vec<PermissionEntry>,
}

/// The one bit per Relay permission that the role editor offers.
const RELAY_ROLE_EDITOR: &[P] = &[
    P::VIEW_CHANNEL,
    P::SEND_MESSAGES,
    P::CONNECT,
    P::STREAM,
    P::MANAGE_CHANNELS,
    P::MANAGE_MESSAGES,
    P::KICK_MEMBERS,
    P::BAN_MEMBERS,
    P::MODERATE_MEMBERS,
    P::CREATE_INSTANT_INVITE,
    P::MANAGE_ROLES,
    P::ADMINISTRATOR,
];
/// A channel rule in Relay can only allow or deny these four.
const RELAY_CHANNEL_EDITOR: &[P] = &[P::VIEW_CHANNEL, P::SEND_MESSAGES, P::CONNECT, P::STREAM];

const GUILD_GENERAL: &[P] = &[
    P::ADMINISTRATOR,
    P::VIEW_AUDIT_LOG,
    P::MANAGE_GUILD,
    P::MANAGE_ROLES,
    P::MANAGE_CHANNELS,
    P::KICK_MEMBERS,
    P::BAN_MEMBERS,
    P::CREATE_INSTANT_INVITE,
    P::CHANGE_NICKNAME,
    P::MANAGE_NICKNAMES,
    P::CREATE_EXPRESSIONS,
    P::MANAGE_EXPRESSIONS,
    P::MANAGE_WEBHOOKS,
];
const GUILD_TEXT: &[P] = &[
    P::SEND_MESSAGES,
    P::SEND_TTS_MESSAGES,
    P::MANAGE_MESSAGES,
    P::PIN_MESSAGES,
    P::EMBED_LINKS,
    P::ATTACH_FILES,
    P::READ_MESSAGE_HISTORY,
    P::MENTION_EVERYONE,
    P::USE_EXTERNAL_EMOJIS,
    P::USE_EXTERNAL_STICKERS,
    P::ADD_REACTIONS,
    P::SEND_POLLS,
    P::SEE_VOTES_ON_ANONYMOUS_POLLS,
    P::BYPASS_SLOWMODE,
];
const ACCESS: &[P] = &[P::VIEW_CHANNEL, P::VIEW_CHANNEL_MEMBERS];
const VOICE: &[P] = &[
    P::CONNECT,
    P::SPEAK,
    P::STREAM,
    P::USE_VAD,
    P::PRIORITY_SPEAKER,
    P::MUTE_MEMBERS,
    P::DEAFEN_MEMBERS,
    P::MOVE_MEMBERS,
    P::UPDATE_RTC_REGION,
];
const CHANNEL_GENERAL: &[P] = &[P::CREATE_INSTANT_INVITE, P::MANAGE_CHANNELS, P::MANAGE_ROLES, P::MANAGE_WEBHOOKS];
/// What forums have after their own three.
const CHANNEL_MESSAGES: &[P] = &[
    P::MANAGE_MESSAGES,
    P::PIN_MESSAGES,
    P::EMBED_LINKS,
    P::ATTACH_FILES,
    P::READ_MESSAGE_HISTORY,
    P::MENTION_EVERYONE,
    P::USE_EXTERNAL_EMOJIS,
    P::USE_EXTERNAL_STICKERS,
    P::ADD_REACTIONS,
    P::SEND_POLLS,
    P::SEE_VOTES_ON_ANONYMOUS_POLLS,
    P::BYPASS_SLOWMODE,
];
const CHANNEL_STAGE: &[P] = &[
    P::CONNECT,
    P::STREAM,
    P::REQUEST_TO_SPEAK,
    P::MODERATE_STAGE,
    P::MUTE_MEMBERS,
    P::MOVE_MEMBERS,
    P::UPDATE_RTC_REGION,
];
const STAGE_REQUEST: &[P] = &[P::REQUEST_TO_SPEAK, P::MODERATE_STAGE];
const THREADS: &[P] =
    &[P::CREATE_PUBLIC_THREADS, P::CREATE_PRIVATE_THREADS, P::SEND_MESSAGES_IN_THREADS, P::MANAGE_THREADS];
const ANNOUNCEMENT_THREADS: &[P] = &[P::CREATE_PUBLIC_THREADS, P::SEND_MESSAGES_IN_THREADS, P::MANAGE_THREADS];
const POLLS: &[P] = &[P::SEND_POLLS, P::SEE_VOTES_ON_ANONYMOUS_POLLS];

fn entries(flags: &[P], scope: PermissionScope) -> Vec<PermissionEntry> {
    let entry = |flag: &P| PermissionEntry {
        title: get_permission_title_descriptor(*flag, scope).unwrap_or_default(),
        description: get_permission_description_descriptor(*flag, scope),
        flag: *flag,
    };
    flags.iter().map(entry).collect()
}

fn spec(category: PermissionCategory, flags: &[P], scope: PermissionScope) -> PermissionSpec {
    PermissionSpec { title: format_permission_category_label(category), permissions: entries(flags, scope) }
}

fn channel_text(channel_type: u32, threads: bool) -> PermissionSpec {
    let mut text = spec(PermissionCategory::MessagesMedia, &[P::SEND_MESSAGES], PermissionScope::Channel);
    text.permissions.extend(entries(CHANNEL_MESSAGES, PermissionScope::Channel));
    let more: &[P] = match channel_type {
        channel_types::GUILD_TEXT | channel_types::GUILD_CATEGORY if threads => THREADS,
        channel_types::GUILD_ANNOUNCEMENT if threads => ANNOUNCEMENT_THREADS,
        _ => &[],
    };
    text.permissions.extend(entries(more, PermissionScope::Channel));
    text
}

fn forum() -> PermissionSpec {
    let own = |flag, title, description| PermissionEntry { title, description: Some(description), flag };
    let mut spec = spec(PermissionCategory::MessagesMedia, &[], PermissionScope::Channel);
    spec.permissions = vec![
        own(P::SEND_MESSAGES, tr!("Create posts"), tr!("Allows members to create posts in this channel.")),
        own(P::SEND_MESSAGES_IN_THREADS, tr!("Send messages in posts"), tr!("Allows members to send messages in posts.")),
        own(
            P::MANAGE_THREADS,
            tr!("Manage posts"),
            tr!("Allows members to rename, close, lock, pin and delete posts, and to edit their tags."),
        ),
    ];
    spec.permissions.extend(entries(CHANNEL_MESSAGES, PermissionScope::Channel));
    spec
}

fn without_polls(mut specs: Vec<PermissionSpec>, polls: bool) -> Vec<PermissionSpec> {
    if !polls {
        specs.iter_mut().for_each(|spec| spec.permissions.retain(|entry| !POLLS.contains(&entry.flag)));
    }
    specs
}

/// Relay communities offer only what Relay can do.
fn only_flags(mut specs: Vec<PermissionSpec>, keep: &[P]) -> Vec<PermissionSpec> {
    specs.iter_mut().for_each(|spec| spec.permissions.retain(|entry| keep.contains(&entry.flag)));
    specs.retain(|spec| !spec.permissions.is_empty());
    specs
}

pub fn generate_channel_permission_specs(channel_type: u32, threads: bool, stages: bool, polls: bool) -> Vec<PermissionSpec> {
    only_flags(without_polls(build_channel_permission_specs(channel_type, threads, stages), polls), RELAY_CHANNEL_EDITOR)
}

fn build_channel_permission_specs(channel_type: u32, threads: bool, stages: bool) -> Vec<PermissionSpec> {
    use PermissionCategory as Category;
    let channel = PermissionScope::Channel;
    let mut specs =
        vec![spec(Category::ChannelAccess, ACCESS, channel), spec(Category::ChannelManagement, CHANNEL_GENERAL, channel)];
    if channel_type == channel_types::GUILD_STAGE_VOICE {
        specs.push(channel_text(channel_type, false));
        specs.push(spec(Category::Stage, CHANNEL_STAGE, channel));
        return specs;
    }
    if threads && THREAD_ONLY_CHANNEL_TYPES.contains(&channel_type) {
        specs.push(forum());
        return specs;
    }
    let is_category = channel_type == channel_types::GUILD_CATEGORY;
    specs.push(channel_text(channel_type, threads));
    if is_category || channel_type == channel_types::GUILD_VOICE {
        specs.push(spec(Category::AudioVideo, VOICE, channel));
    }
    if is_category && stages {
        specs.push(spec(Category::Stage, STAGE_REQUEST, channel));
    }
    specs
}

pub fn generate_permission_spec(threads: bool, stages: bool, polls: bool) -> Vec<PermissionSpec> {
    only_flags(without_polls(build_permission_spec(threads, stages), polls), RELAY_ROLE_EDITOR)
}

fn build_permission_spec(threads: bool, stages: bool) -> Vec<PermissionSpec> {
    use PermissionCategory as Category;
    let guild = PermissionScope::Guild;
    let mut text = spec(Category::MessagesMedia, GUILD_TEXT, guild);
    if threads {
        text.permissions.extend(entries(THREADS, guild));
    }
    let mut specs = vec![
        spec(Category::CommunityWide, GUILD_GENERAL, guild),
        spec(Category::ChannelAccess, ACCESS, guild),
        text,
        spec(Category::Moderation, &[P::MODERATE_MEMBERS], guild),
        spec(Category::AudioVideo, VOICE, guild),
    ];
    if stages {
        specs.push(spec(Category::Stage, STAGE_REQUEST, guild));
    }
    specs
}

#[derive(Clone, Debug, PartialEq)]
pub struct BotPermissionOption {
    /// The permission's name in the source.
    pub id: &'static str,
    pub label: Str,
}

pub fn get_permission_flag_by_key(key: &str) -> Option<P> {
    P::NAMED.iter().find(|(name, _)| *name == key).map(|(_, flag)| *flag)
}

pub fn get_all_bot_permissions(threads: bool, stages: bool) -> Vec<BotPermissionOption> {
    let entries = generate_permission_spec(threads, stages, true).into_iter().flat_map(|spec| spec.permissions);
    let option = |entry: PermissionEntry| {
        let (id, _) = P::NAMED.iter().find(|(_, flag)| *flag == entry.flag)?;
        Some(BotPermissionOption { id, label: entry.title })
    };
    entries.filter_map(option).collect()
}

pub fn format_permission_label(permission: P, prefer_channel_singular: bool) -> Str {
    let channel = prefer_channel_singular && permission == P::MANAGE_CHANNELS;
    let scope = if channel { PermissionScope::Channel } else { PermissionScope::Guild };
    get_permission_title_descriptor(permission, scope).unwrap_or_else(|| tr!("Unknown permission"))
}

pub fn format_bot_permissions_query(permissions: &[Str]) -> String {
    let flags = permissions.iter().filter_map(|key| get_permission_flag_by_key(key));
    flags.fold(P::NONE, |all, flag| all | flag).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_has_a_title() {
        let mut all = build_permission_spec(true, true);
        for kind in [0, 2, 4, 5, 13, 15] {
            all.extend(build_channel_permission_specs(kind, true, true));
        }
        assert!(all.iter().flat_map(|spec| &spec.permissions).all(|entry| !entry.title.is_empty() && entry.description.is_some()));
    }

    #[test]
    fn relay_offers_what_it_can_do() {
        let flags = |specs: Vec<PermissionSpec>| -> Vec<Vec<P>> {
            specs.iter().map(|spec| spec.permissions.iter().map(|entry| entry.flag).collect()).collect()
        };
        assert_eq!(
            flags(generate_channel_permission_specs(channel_types::GUILD_VOICE, true, true, true)),
            [vec![P::VIEW_CHANNEL], vec![P::SEND_MESSAGES], vec![P::CONNECT, P::STREAM]]
        );
        assert_eq!(flags(generate_permission_spec(true, true, true)).concat().len(), RELAY_ROLE_EDITOR.len());
        assert_eq!(format_bot_permissions_query(&["KICK_MEMBERS".into(), "?".into()]), "2");
    }
}
