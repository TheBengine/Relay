// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ThreadRoster.ts

#[derive(Default)]
pub struct ThreadRosterStore {}

rx::store!(pub fn thread_roster() -> ThreadRosterStore = ThreadRosterStore::default(););
