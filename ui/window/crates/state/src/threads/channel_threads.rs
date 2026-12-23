// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ChannelThreads.ts

#[derive(Default)]
pub struct ChannelThreadsStore {}

rx::store!(pub fn channel_threads() -> ChannelThreadsStore = ChannelThreadsStore::default(););
