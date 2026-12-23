// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/utils/ChannelFollowUtils.ts

use crate::channel::channel::Channel;
use crate::channel::content_warning_utils::{get_effective_channel_content_warning, get_effective_channel_mature_content};
use crate::permissions::permission::On;
use crate::{channels, guilds, permission, Guild};
use base::constants::channel_constants::CHANNEL_FOLLOW_TARGET_TYPES;
use base::constants::{channel_constants::channel_types, guild_constants::content_warning_level};
use base::{tr, Id, Permissions, Str};
use std::cmp::Ordering;
use std::rc::Rc;

pub fn follow_descriptor() -> Str {
    tr!("Follow")
}
pub fn follow_channel_descriptor() -> Str {
    tr!("Follow channel")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelFollowSourceRestriction {
    AgeRestricted,
    ContentWarning,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelFollowTarget {
    pub channel: Rc<Channel>,
    pub category_name: Option<Str>,
}

fn guild_of(channel: &Channel) -> Option<Rc<Guild>> {
    guilds().get_guild(channel.guild_id?)
}

fn has_content_warning(channel: &Channel) -> bool {
    get_effective_channel_content_warning(channel, guild_of(channel).as_deref()).level == content_warning_level::CONTENT_WARNING
}

fn is_age_restricted(channel: &Channel) -> bool {
    get_effective_channel_mature_content(channel, guild_of(channel).as_deref())
}

pub fn get_channel_follow_source_restriction(source: &Channel) -> Option<ChannelFollowSourceRestriction> {
    if is_age_restricted(source) {
        return Some(ChannelFollowSourceRestriction::AgeRestricted);
    }
    has_content_warning(source).then_some(ChannelFollowSourceRestriction::ContentWarning)
}

fn is_allowed_follow_target(restriction: Option<ChannelFollowSourceRestriction>, target: &Channel) -> bool {
    match restriction {
        Some(ChannelFollowSourceRestriction::AgeRestricted) => is_age_restricted(target),
        Some(ChannelFollowSourceRestriction::ContentWarning) => is_age_restricted(target) || has_content_warning(target),
        None => true,
    }
}

/// `a.localeCompare(b)`
fn compare_names(a: &str, b: &str, options: &str) -> Ordering {
    base::time::compare(a, b, &base::time::system_locale(), options)
}

pub fn get_follow_target_guilds(restriction: Option<ChannelFollowSourceRestriction>) -> Vec<Rc<Guild>> {
    let mut found: Vec<Rc<Guild>> = guilds().get_guilds().iter().cloned().collect();
    found.retain(|guild| !get_follow_target_channels(guild.id, restriction).is_empty());
    found.sort_by(|a, b| compare_names(&a.name, &b.name, r#"{"numeric":true,"sensitivity":"base"}"#));
    found
}

pub fn can_follow_announcement_channel(channel: &Channel) -> bool {
    channel.kind == channel_types::GUILD_ANNOUNCEMENT
        && guilds().get_guilds().iter().any(|guild| permission().can(Permissions::MANAGE_WEBHOOKS, On::Guild(guild.id)))
}

pub fn get_follow_target_channels(
    guild_id: Id,
    restriction: Option<ChannelFollowSourceRestriction>,
) -> Vec<ChannelFollowTarget> {
    let asked = Permissions::MANAGE_WEBHOOKS | Permissions::VIEW_CHANNEL;
    let mut result: Vec<ChannelFollowTarget> = channels()
        .get_guild_channels(guild_id)
        .iter()
        .filter(|channel| CHANNEL_FOLLOW_TARGET_TYPES.contains(&channel.kind) && permission().can(asked, *channel))
        .filter(|channel| is_allowed_follow_target(restriction, channel))
        .map(|channel| {
            let category = channel.parent_id.and_then(|id| channels().get_channel(id));
            ChannelFollowTarget { channel: channel.clone(), category_name: category.and_then(|category| category.name.clone()) }
        })
        .collect();
    result.sort_by(|a, b| {
        let name = |target: &ChannelFollowTarget| target.category_name.clone().filter(|name| !name.is_empty());
        match (name(a), name(b)) {
            _ if a.category_name == b.category_name => {
                a.channel.position.unwrap_or(0).cmp(&b.channel.position.unwrap_or(0))
            }
            (None, _) => Ordering::Less,
            (_, None) => Ordering::Greater,
            (Some(a), Some(b)) => compare_names(&a, &b, "{}"),
        }
    });
    result
}

pub fn get_follower_webhook_target_channels(
    guild_id: Id,
    source_channel_id: Option<Id>,
    current_channel_id: Id,
) -> Vec<Rc<Channel>> {
    let source = source_channel_id.and_then(|id| channels().get_channel(id));
    let restriction = source.and_then(|source| get_channel_follow_source_restriction(&source));
    let targets = get_follow_target_channels(guild_id, restriction);
    let mut targets: Vec<Rc<Channel>> = targets.into_iter().map(|target| target.channel).collect();
    if !targets.iter().any(|channel| channel.id == current_channel_id) {
        if let Some(current) = channels().get_channel(current_channel_id) {
            targets.insert(0, current);
        }
    }
    targets
}
