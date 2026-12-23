// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/utils/LimitContext.ts

use base::{Id, Str};

/// Whose limit is asked for (`LimitMatchContext`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LimitContext {
    pub traits: Vec<Str>,
    pub guild_features: Vec<Str>,
}

fn without_empty(list: &[Str]) -> Vec<Str> {
    list.iter().filter(|item| !item.is_empty()).cloned().collect()
}

pub fn current() -> LimitContext {
    build(None, None, None)
}

/// `traits`: mine if `None`. `guild_features`: those of the community if `None`.
/// `guild_id`: `None` is where I am now, `Some(None)` is no community.
pub fn build(traits: Option<&[Str]>, guild_features: Option<&[Str]>, guild_id: Option<Option<Id>>) -> LimitContext {
    let traits = match traits {
        Some(traits) => without_empty(traits),
        None => {
            let me = crate::users().current_user_id().and_then(|id| crate::users().get_user(id));
            me.map(|me| without_empty(&me.traits)).unwrap_or_default()
        }
    };
    let guild_features = match guild_features {
        Some(features) => without_empty(features),
        None => get_guild_features(guild_id),
    };
    LimitContext { traits, guild_features }
}

fn get_guild_features(guild_id: Option<Option<Id>>) -> Vec<Str> {
    let guild_id = guild_id.unwrap_or_else(|| {
        let channel = crate::selected_channel().current_channel_id().and_then(|id| crate::channels().get_channel(id));
        channel.and_then(|channel| channel.guild_id).or_else(|| crate::selected_guild().selected_guild_id())
    });
    let guild = guild_id.and_then(|id| crate::guilds().get_guild(id));
    guild.map(|guild| without_empty(&guild.features)).unwrap_or_default()
}

pub fn premium() -> LimitContext {
    LimitContext { traits: vec!["premium".into()], guild_features: Vec::new() }
}

pub fn stock() -> LimitContext {
    premium()
}

pub fn free() -> LimitContext {
    LimitContext::default()
}

pub fn restricted() -> LimitContext {
    free()
}
