// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/Dimension.ts

use base::Id;
use view::prelude::*;

rx::store!(
    /// Where each channel, community and list was scrolled to. Its owner calls `reset` when the account changes.
    pub fn dimension() -> Dimension = Dimension::default();
);

const BOTTOM_TOLERANCE: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelDimensions {
    pub scroll_top: f64,
    pub scroll_height: f64,
    pub offset_height: f64,
}

#[derive(Default)]
pub struct Dimension {
    channels: ObsMap<Id, ChannelDimensions>,
    guilds: ObsMap<Id, f64>,
    guild_list: Obs<f64>,
}

impl Dimension {
    pub fn channel(&self, channel_id: Id) -> Option<ChannelDimensions> {
        self.channels.get(&channel_id)
    }
    /// Also true for a channel that was never open.
    pub fn channel_pinned_to_end(&self, channel_id: Id) -> bool {
        self.channel(channel_id)
            .is_none_or(|at| at.scroll_top >= at.scroll_height - at.offset_height - BOTTOM_TOLERANCE)
    }
    pub fn record_channel(&self, channel_id: Id, dimensions: ChannelDimensions) {
        if rx::untracked(|| self.channel(channel_id)) != Some(dimensions) {
            self.channels.insert(channel_id, dimensions);
        }
    }
    /// Also when a call starts there: the column has another height then.
    pub fn forget_channel(&self, channel_id: Id) {
        self.channels.remove(&channel_id);
    }

    pub fn guild_scroll_top(&self, guild_id: Id) -> Option<f64> {
        self.guilds.get(&guild_id)
    }
    pub fn update_guild(&self, guild_id: Id, scroll_top: f64) {
        self.guilds.insert(guild_id, scroll_top);
    }

    pub fn guild_list_scroll_top(&self) -> f64 {
        self.guild_list.get()
    }
    pub fn update_guild_list(&self, scroll_top: f64) {
        self.guild_list.set(scroll_top);
    }

    pub fn reset(&self) {
        self.channels.clear();
        self.guilds.clear();
        self.guild_list.set(0.0);
    }
}
