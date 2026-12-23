// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/Dimension.ts

//! Where channels and lists were scrolled to.

use base::Id;
use rx::{Obs, ObsMap};

const BOTTOM_TOLERANCE: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelDimensions {
    pub scroll_top: f64,
    pub scroll_height: f64,
    pub offset_height: f64,
}

#[derive(Default)]
pub struct DimensionStore {
    channel_dimensions: ObsMap<Id, ChannelDimensions>,
    guild_dimensions: ObsMap<Id, f64>,
    guild_list_scroll_top: Obs<f64>,
}

impl DimensionStore {
    pub fn channel_dimensions_for(&self, channel_id: Id) -> Option<ChannelDimensions> {
        self.channel_dimensions.get(&channel_id)
    }

    /// The `scrollTop` of its channel list.
    pub fn guild_dimensions_for(&self, guild_id: Id) -> Option<f64> {
        self.guild_dimensions.get(&guild_id)
    }

    /// `scrollTop`
    pub fn current_guild_list_dimensions(&self) -> f64 {
        self.guild_list_scroll_top.get()
    }

    pub fn channel_pinned_to_end(&self, channel_id: Id) -> bool {
        self.channel_dimensions
            .get(&channel_id)
            .is_none_or(|at| at.scroll_top >= at.scroll_height - at.offset_height - BOTTOM_TOLERANCE)
    }

    /// `None` forgets them.
    pub fn record_channel_dimensions(&self, channel_id: Id, dimensions: Option<ChannelDimensions>) {
        match dimensions {
            Some(dimensions) => self.channel_dimensions.insert(channel_id, dimensions),
            None => self.forget_channel_dimensions(channel_id),
        }
    }

    pub fn update_guild_dimensions(&self, guild_id: Id, scroll_top: f64) {
        self.guild_dimensions.insert(guild_id, scroll_top);
    }

    pub fn update_guild_list_dimensions(&self, scroll_top: f64) {
        self.guild_list_scroll_top.set(scroll_top);
    }

    pub fn forget_channel_dimensions(&self, channel_id: Id) {
        self.channel_dimensions.remove(&channel_id);
    }

    pub fn handle_call_create(&self, channel_id: Id) {
        self.forget_channel_dimensions(channel_id);
    }

    pub fn reset(&self) {
        rx::batch(|| {
            self.channel_dimensions.clear();
            self.guild_dimensions.clear();
            self.guild_list_scroll_top.set(0.0);
        });
    }
}

rx::store!(pub fn dimension() -> DimensionStore = DimensionStore::default(););
