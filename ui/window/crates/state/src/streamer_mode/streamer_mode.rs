// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/streamer_mode/state/StreamerMode.ts

#[derive(Default)]
pub struct StreamerModeStore {}

rx::store!(pub fn streamer_mode() -> StreamerModeStore = StreamerModeStore::default(););
