// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ContentWarningUtils.ts

use crate::channel::channel::Channel;
use crate::guild::guild::Guild;
use base::constants::guild_constants::content_warning_level::INHERIT;
use base::{tr, Str};
use std::rc::Rc;

/// Where a setting comes from. A later one is more particular than an earlier one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectiveSource {
    #[default]
    None,
    Guild,
    Parent,
    Channel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EffectiveContentWarning {
    pub level: u32,
    pub text: Option<Str>,
    pub source: EffectiveSource,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectiveMatureContentResult {
    pub value: bool,
    pub source: EffectiveSource,
}

fn get_parent_category(channel: &Channel) -> Option<Rc<Channel>> {
    if channel.is_guild_category() {
        return None;
    }
    crate::channels().get_channel(channel.parent_id?).filter(|parent| parent.is_guild_category())
}

pub fn get_effective_channel_mature_content(channel: &Channel, guild: Option<&Guild>) -> bool {
    resolve_effective_channel_mature_content(channel, guild).value
}

pub fn resolve_effective_channel_mature_content(channel: &Channel, guild: Option<&Guild>) -> EffectiveMatureContentResult {
    let result = |value, source| EffectiveMatureContentResult { value, source };
    if let Some(value) = channel.nsfw_override {
        return result(value, EffectiveSource::Channel);
    }
    if let Some(value) = get_parent_category(channel).and_then(|parent| parent.nsfw_override) {
        return result(value, EffectiveSource::Parent);
    }
    guild.map_or(result(false, EffectiveSource::None), |guild| result(guild.nsfw, EffectiveSource::Guild))
}

pub fn get_effective_channel_content_warning(channel: &Channel, guild: Option<&Guild>) -> EffectiveContentWarning {
    let warning = |level, text: &Option<Str>, source| EffectiveContentWarning { level, text: text.clone(), source };
    if channel.content_warning_level != INHERIT {
        return warning(channel.content_warning_level, &channel.content_warning_text, EffectiveSource::Channel);
    }
    if let Some(parent) = get_parent_category(channel).filter(|parent| parent.content_warning_level != INHERIT) {
        return warning(parent.content_warning_level, &parent.content_warning_text, EffectiveSource::Parent);
    }
    match guild.filter(|guild| guild.content_warning_level != INHERIT) {
        Some(guild) => warning(guild.content_warning_level, &guild.content_warning_text, EffectiveSource::Guild),
        None => warning(INHERIT, &None, EffectiveSource::None),
    }
}

pub fn get_default_content_warning_text() -> Str {
    tr!("This contains sensitive content.")
}
