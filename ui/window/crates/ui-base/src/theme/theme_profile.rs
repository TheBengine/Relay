// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/state/ThemeProfile.ts

//! The look that counts now. The source has two, one for the desktop program and one for the
//! account (`AccountThemeMode.ts`, `InstallationTheme.ts`, `ThemeEditTarget.ts`); in a
//! browser's window it is always the account's, so only that one is here.

use super::account_theme::{account_theme, ThemeType};
use super::theme::theme;
use super::theme_library::theme_library;
use crate::accessibility::{accessibility, CUSTOM_THEME_KEY, CUSTOM_THEME_SYNC_KEY};
use host::storage::{app, keys, StorageChange};
use view::prelude::*;

const PROFILE_KEYS: [&str; 4] =
    [keys::ACCOUNT_THEME, keys::THEME_LIBRARY_ACCOUNT_ENABLED_IDS, CUSTOM_THEME_KEY, CUSTOM_THEME_SYNC_KEY];

rx::store! {
    pub fn theme_profile() -> ThemeProfile = {
        app().on_change(|change| theme_profile().take(change)).forever();
        ThemeProfile { ready: Obs::new(false), preview: Obs::new(None) }
    };
}

/// CSS of a theme that is being edited and not saved yet.
#[derive(Clone, PartialEq)]
pub struct ThemePreview {
    pub id: Str,
    pub css: Str,
}

pub struct ThemeProfile {
    ready: Obs<bool>,
    preview: Obs<Option<ThemePreview>>,
}

impl ThemeProfile {
    pub fn is_ready(&self) -> bool {
        self.ready.get()
    }
    pub fn theme_preference(&self) -> ThemeType {
        account_theme().theme_preference()
    }
    pub fn custom_theme_css(&self) -> Option<Str> {
        accessibility().custom_theme_css()
    }
    pub fn enabled_theme_ids(&self) -> Vec<Str> {
        theme_library().enabled_ids()
    }
    /// The CSS of every theme that is switched on.
    pub fn active_theme_css(&self) -> Str {
        theme_library().theme_css_for(&self.enabled_theme_ids(), self.preview.get().as_ref())
    }
    /// For the CSS editor (`ThemeSettingsState.themePreview`).
    pub fn set_preview(&self, preview: Option<ThemePreview>) {
        self.preview.set(preview);
    }

    pub fn reload(&self) {
        rx::batch(|| {
            account_theme().load();
            theme_library().load_account_enabled_ids();
            accessibility().load_custom_theme_css_from_storage();
        });
    }
    /// The account's values can be read: until then the theme of the last time shows.
    /// [`migrate_theme_profiles`](super::migrate_theme_profiles) does it.
    pub fn mark_ready(&self) {
        rx::batch(|| {
            self.reload();
            self.ready.set(true);
        });
        theme().keep_for_next_start();
    }

    fn take(&self, change: &StorageChange) {
        let own = change.key.as_deref().is_none_or(|key| PROFILE_KEYS.contains(&key));
        if own && (change.key.is_none() || change.external || change.new.is_none()) {
            self.reload();
        }
    }
}
