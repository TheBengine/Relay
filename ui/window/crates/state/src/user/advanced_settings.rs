// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/AdvancedSettings.ts

#[derive(Default)]
pub struct AdvancedSettingsStore {}

rx::store!(pub fn advanced_settings() -> AdvancedSettingsStore = AdvancedSettingsStore::default(););
