// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/invite/state/Invites.ts

#[derive(Default)]
pub struct InvitesStore {}

rx::store!(pub fn invites() -> InvitesStore = InvitesStore::default(););
