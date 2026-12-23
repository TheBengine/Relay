// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/OwnProfileBadges.ts

#[derive(Default)]
pub struct OwnProfileBadgesStore {}

rx::store!(pub fn own_profile_badges() -> OwnProfileBadgesStore = OwnProfileBadgesStore::default(););
