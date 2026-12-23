// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ContentWarningUtils.ts

use crate::channel::channel::Channel;
use crate::{channels, Guild};
use base::constants::guild_constants::content_warning_level;
use base::{tr, Str};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectiveSource {
    Channel,
    Parent,
    Guild,
    None,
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
    channels().get_channel(channel.parent_id?).filter(|parent| parent.is_guild_category())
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
    let told = |level: u32, text: &Option<Str>, source| {
        (level != content_warning_level::INHERIT).then(|| EffectiveContentWarning { level, text: text.clone(), source })
    };
    told(channel.content_warning_level, &channel.content_warning_text, EffectiveSource::Channel)
        .or_else(|| {
            let parent = get_parent_category(channel)?;
            told(parent.content_warning_level, &parent.content_warning_text, EffectiveSource::Parent)
        })
        .or_else(|| {
            let guild = guild?;
            told(guild.content_warning_level, &guild.content_warning_text, EffectiveSource::Guild)
        })
        .unwrap_or(EffectiveContentWarning { level: content_warning_level::INHERIT, text: None, source: EffectiveSource::None })
}

pub fn get_default_content_warning_text() -> Str {
    tr!("This contains sensitive content.")
}
