// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/state/WindowsFont.ts

use host::storage::{keys, persist};
use view::prelude::*;

/// 10 October 2026.
pub const WINDOWS_FONT_CHANGED_AT_MS: f64 = 1_791_590_400_000.0;

rx::store! { fn store() -> WindowsFont = WindowsFont::default(); }

#[derive(Default)]
pub struct WindowsFont {
    use_fluxer_sans: Obs<bool>,
    nagbar_dismissed: Obs<bool>,
    started: std::cell::Cell<bool>,
}

/// Whether the window uses its own font on Windows; the class `windows-fluxer-sans` on `<html>`.
pub fn windows_font() -> &'static WindowsFont {
    let store = store();
    if !store.started.replace(true) {
        persist(keys::WINDOWS_FONT)
            .field("useFluxerSans", &store.use_fluxer_sans)
            .field("nagbarDismissed", &store.nagbar_dismissed)
            .sync_across_tabs()
            .start();
    }
    store
}

impl WindowsFont {
    pub fn use_fluxer_sans(&self) -> bool {
        self.use_fluxer_sans.get()
    }
    pub fn nagbar_dismissed(&self) -> bool {
        self.nagbar_dismissed.get()
    }
    pub fn set_use_fluxer_sans(&self, value: bool) {
        rx::batch(|| {
            self.use_fluxer_sans.set(value);
            if value {
                self.nagbar_dismissed.set(true);
            }
        });
    }
    pub fn dismiss_nagbar(&self) {
        self.nagbar_dismissed.set(true);
    }
}
