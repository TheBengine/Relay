// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/state/ThemeProfileMigration.ts

use super::account_theme::AccountThemeSnapshot;
use super::theme_library_db::enabled_theme_ids;
use super::theme_profile::theme_profile;
use host::storage::{app, keys};

async fn migrate() {
    if app().get(keys::THEME_PROFILES_MIGRATED).is_some() {
        return;
    }
    let legacy = app().get(keys::THEME).and_then(|raw| AccountThemeSnapshot::parse(&raw));
    let enabled = enabled_theme_ids().await;
    app().flush().await;
    let set_if_absent = |key: &str, value: String| {
        if app().get(key).is_none() {
            app().set(key, value);
        }
    };
    if let Some(legacy) = legacy {
        set_if_absent(keys::ACCOUNT_THEME, legacy.text());
    }
    set_if_absent(keys::THEME_LIBRARY_ACCOUNT_ENABLED_IDS, serde_json::to_string(&enabled).unwrap_or_default());
    for unused in ["ThemeStudio:section", "ThemeStudio:librarySplit"] {
        app().remove(unused);
    }
    app().set(keys::THEME_PROFILES_MIGRATED, "1");
}

/// Await it at the start, once the account's storage is open: reads the look, moving it from its old place first.
///
/// The source also moves it into the storage of accounts that are not signed in now; `host::storage` cannot reach those.
pub async fn migrate_theme_profiles() {
    migrate().await;
    theme_profile().mark_ready();
}
