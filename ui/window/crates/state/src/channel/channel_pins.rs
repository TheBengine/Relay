// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/ChannelPins.ts

#[derive(Default)]
pub struct ChannelPinsStore {}

rx::store!(pub fn channel_pins() -> ChannelPinsStore = ChannelPinsStore::default(););
