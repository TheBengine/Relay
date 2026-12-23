// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/ChannelDisplayName.ts

#[derive(Default)]
pub struct ChannelDisplayNameStore {}

rx::store!(pub fn channel_display_name() -> ChannelDisplayNameStore = ChannelDisplayNameStore::default(););
