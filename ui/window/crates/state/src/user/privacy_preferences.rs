// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/PrivacyPreferences.ts

#[derive(Default)]
pub struct PrivacyPreferencesStore {}

rx::store!(pub fn privacy_preferences() -> PrivacyPreferencesStore = PrivacyPreferencesStore::default(););
