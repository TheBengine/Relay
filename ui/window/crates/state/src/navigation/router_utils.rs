// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/navigation/utils/RouterUtils.ts

use crate::channel::link_channel_commands::{open_link_channel, OpenLinkChannelOptions};
use base::constants::channel_constants::channel_types;
use base::{Id, Str};

/// Tests without a browser stay where they are.
const IN_BROWSER: bool = cfg!(target_arch = "wasm32");

pub fn get_current_path() -> Str {
    if IN_BROWSER { router::get_current_path().into() } else { Str::default() }
}

/// Nothing happens when it is there already, or when the path is the one of a link channel, which is opened instead.
pub fn transition_to(path: impl Into<Str>) {
    if IN_BROWSER {
        router::transition_to(&path.into());
    }
}

pub fn replace_with(path: impl Into<Str>) {
    if IN_BROWSER {
        router::replace_with(&path.into());
    }
}

/// "Back" stops here (`HistoryAdapter.markBoundary`).
pub fn mark_history_boundary() {
    if IN_BROWSER {
        router::history().mark_boundary();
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
