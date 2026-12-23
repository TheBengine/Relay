// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/presence/state/LocalPresence.ts

#[derive(Default)]
pub struct LocalPresenceStore {}

rx::store!(pub fn local_presence() -> LocalPresenceStore = LocalPresenceStore::default(););
