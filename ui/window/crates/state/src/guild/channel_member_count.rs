// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/ChannelMemberCount.ts

#[derive(Default)]
pub struct ChannelMemberCountStore {}

rx::store!(pub fn channel_member_count() -> ChannelMemberCountStore = ChannelMemberCountStore::default(););
