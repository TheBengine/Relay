// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/navigation/state/SelectedChannel.ts

#[derive(Default)]
pub struct SelectedChannelStore {}

rx::store!(pub fn selected_channel() -> SelectedChannelStore = SelectedChannelStore::default(););
