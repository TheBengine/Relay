// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/UserSettings.ts

#[derive(Default)]
pub struct UserSettingsStore {}

rx::store!(pub fn user_settings() -> UserSettingsStore = UserSettingsStore::default(););
