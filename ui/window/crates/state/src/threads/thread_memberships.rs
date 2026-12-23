// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ThreadMemberships.ts

#[derive(Default)]
pub struct ThreadMembershipsStore {}

rx::store!(pub fn thread_memberships() -> ThreadMembershipsStore = ThreadMembershipsStore::default(););
