// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/state/Theme.ts, without the desktop programs

use super::account_theme::ThemeType;
use super::theme_profile::theme_profile;
use host::storage::{app, keys};
use std::cell::Cell;
use view::prelude::*;

rx::store! {
    /// `theme().effective_theme()` is the theme that shows: never [`ThemeType::System`].
    pub fn theme() -> Theme = Theme { system_prefers_dark: Obs::new(watch_system()), kept: Cell::new(false) };
}

pub struct Theme {
    system_prefers_dark: Obs<bool>,
    kept: Cell<bool>,
}

fn watch_system() -> bool {
    let Ok(Some(query)) = dom::window().match_media("(prefers-color-scheme: dark)") else { return false };
    Listener::new(&query, "change", |event: web::MediaQueryListEvent| theme().system_prefers_dark.set(event.matches()))
        .forever();
    query.matches()
}

impl Theme {
    pub fn system_prefers_dark(&self) -> bool {
        self.system_prefers_dark.get()
    }

    /// Before the account is known: what showed last time.
    pub fn effective_theme(&self) -> ThemeType {
        if !theme_profile().is_ready() {
            let early = app().get(keys::THEME_PREBOOT_MIRROR).and_then(|name| ThemeType::from_name(&name));
            if let Some(early) = early.filter(|theme| *theme != ThemeType::System) {
                return early;
            }
        }
        match theme_profile().theme_preference() {
            ThemeType::System if self.system_prefers_dark() => ThemeType::Dark,
            ThemeType::System => ThemeType::Light,
            theme => theme,
        }
    }

    /// Keeps what shows for the start of the page, from now on.
    pub(super) fn keep_for_next_start(&self) {
        if !self.kept.replace(true) {
            let keep = || app().set(keys::THEME_PREBOOT_MIRROR, theme().effective_theme().as_str());
            std::mem::forget(rx::autorun(keep));
        }
    }
}
