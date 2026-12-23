// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/presence/state/Presence.ts

#[derive(Default)]
pub struct PresenceStore {}

rx::store!(pub fn presence() -> PresenceStore = PresenceStore::default(););
