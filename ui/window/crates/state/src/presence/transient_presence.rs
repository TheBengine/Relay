// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/presence/state/TransientPresence.ts

#[derive(Default)]
pub struct TransientPresenceStore {}

rx::store!(pub fn transient_presence() -> TransientPresenceStore = TransientPresenceStore::default(););
