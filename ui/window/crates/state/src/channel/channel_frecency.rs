// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/ChannelFrecency.ts

#[derive(Default)]
pub struct ChannelFrecencyStore {}

rx::store!(pub fn channel_frecency() -> ChannelFrecencyStore = ChannelFrecencyStore::default(););
