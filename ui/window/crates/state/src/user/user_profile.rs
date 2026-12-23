// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/UserProfile.ts

#[derive(Default)]
pub struct UserProfileStore {}

rx::store!(pub fn user_profile() -> UserProfileStore = UserProfileStore::default(););
