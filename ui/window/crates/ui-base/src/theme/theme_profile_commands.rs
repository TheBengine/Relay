// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/commands/ThemeProfileCommands.ts, for the account's look

use super::account_theme::{account_theme, ThemeType};
use super::theme_library::theme_library;
use crate::accessibility::{accessibility, AccessibilityPatch};
use std::cell::RefCell;
use view::prelude::*;

thread_local! {
    static SAVE: RefCell<Option<Callback<ThemeType>>> = const { RefCell::new(None) };
}

/// For the owner of the account's settings: `UserSettingsCommands.update({theme})`.
pub fn save_synced_theme_with(save: impl Fn(ThemeType) + 'static) {
    SAVE.set(Some(Callback::new(save)));
}

/// What the user picks in the settings. A theme for all devices goes to the server, which answers
/// with [`update_server_theme`](super::AccountTheme::update_server_theme).
pub fn set_theme_preference(theme: ThemeType) {
    let save = SAVE.with_borrow(Clone::clone).filter(|_| untracked(|| account_theme().sync_across_devices()));
    match save {
        Some(save) => save.call(theme),
        None => account_theme().set_theme(theme),
    }
}
pub fn set_signed_out_theme_preference(theme: ThemeType) {
    account_theme().set_theme(theme);
}
pub fn set_sync_across_devices(sync: bool) {
    account_theme().set_sync_across_devices(sync);
}
pub fn set_custom_theme_css(css: Option<Str>) {
    accessibility().update_settings(AccessibilityPatch { custom_theme_css: Some(css), ..Default::default() });
}
pub fn set_theme_enabled(id: &str, enabled: bool) {
    theme_library().set_theme_enabled(id, enabled);
}
/// One place up or down among the themes that are on.
pub fn move_enabled_theme(id: &str, up: bool) {
    theme_library().move_enabled_theme(id, up);
}
