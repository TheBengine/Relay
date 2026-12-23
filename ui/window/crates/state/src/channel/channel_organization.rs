// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/utils/ChannelOrganization.ts

use crate::channel::channel_ordering::compare_channel_ordering;
use crate::Channel;
use base::constants::channel_constants::channel_types::*;
use base::Id;
use std::rc::Rc;

pub fn is_text_channel(channel: &Channel) -> bool {
    matches!(channel.kind, GUILD_TEXT | GUILD_ANNOUNCEMENT | GUILD_LINK) || channel.is_thread_only()
}

/// Relay has no stages, so they are not listed (`StageChannels.supported`).
fn is_voice_channel(channel: &Channel) -> bool {
    channel.kind == GUILD_VOICE
}

pub fn is_category(channel: &Channel) -> bool {
    channel.kind == GUILD_CATEGORY
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChannelGroup {
    /// `None`: the channels above every category.
    pub category: Option<Rc<Channel>>,
    pub text_channels: Vec<Rc<Channel>>,
    pub voice_channels: Vec<Rc<Channel>>,
}

/// The channels of a community as its list shows them.
pub fn organize_channels(channels: &[Rc<Channel>]) -> Vec<ChannelGroup> {
    let mut ordered = channels.to_vec();
    ordered.sort_by(|a, b| compare_channel_ordering(a, b));
    let within = |parent: Option<Id>, wanted: fn(&Channel) -> bool| -> Vec<Rc<Channel>> {
        ordered.iter().filter(|channel| channel.parent_id == parent && wanted(channel)).cloned().collect()
    };
    let group = |category: Option<Rc<Channel>>| {
        let parent = category.as_ref().map(|category| category.id);
        ChannelGroup {
            category,
            text_channels: within(parent, is_text_channel),
            voice_channels: within(parent, is_voice_channel),
        }
    };
    let categories = ordered.iter().filter(|channel| is_category(channel)).cloned();
    std::iter::once(None).chain(categories.map(Some)).map(group).collect()
}
