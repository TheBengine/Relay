// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/navigation/utils/RouterUtils.ts

use crate::channel::link_channel_commands::{open_link_channel, OpenLinkChannelOptions};
use crate::slots;
use base::constants::channel_constants::channel_types;
use base::{Id, Str};

/// The router itself is outside of this crate; it fills the slots.
pub fn get_current_path() -> Str {
    slots::ROUTER_PATH.is_filled().then(|| slots::ROUTER_PATH.call(())).flatten().unwrap_or_default()
}

/// Whoever fills the slot looks first whether it is there already, and asks [`try_intercept_channel_navigation_path`].
pub fn transition_to(path: impl Into<Str>) {
    if slots::NAVIGATE.is_filled() {
        slots::NAVIGATE.call(path.into());
    }
}

pub fn replace_with(path: impl Into<Str>) {
    if slots::REPLACE_ROUTE.is_filled() {
        slots::REPLACE_ROUTE.call(path.into());
    }
}

/// `ChannelNavigationGuard.ts`: the path is the one of a link channel, which was opened instead.
pub fn try_intercept_channel_navigation_path(path: &str) -> bool {
    let end = path.find(['?', '#']).unwrap_or(path.len());
    let segments: Vec<&str> = path[..end].split('/').filter(|segment| !segment.is_empty()).collect();
    let ["channels", guild, channel, rest @ ..] = segments.as_slice() else { return false };
    if rest.len() > 1 {
        return false;
    }
    let Some(channel) = Id::parse(channel).and_then(|id| crate::channels().get_channel(id)) else { return false };
    if channel.is_private() {
        return false;
    }
    let guild = Id::parse(guild);
    let is_place = guild == Some(Id::FAVORITES) || guild == Some(Id::ME);
    if !is_place && channel.guild_id.is_some() && channel.guild_id != guild {
        return false;
    }
    channel.kind == channel_types::GUILD_LINK && open_link_channel(&channel, OpenLinkChannelOptions::default())
}
