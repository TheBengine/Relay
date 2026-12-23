// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/accessibility/state/ScreenReaderAnnouncements.ts

use base::Str;
use host::timers::Timer;
use rx::Obs;
use std::cell::RefCell;

const ANNOUNCEMENT_RESET_DELAY_MS: f64 = 100.0;

/// What `ScreenReaderAnnouncer` reads aloud.
#[derive(Default)]
pub struct ScreenReaderAnnouncementsStore {
    message: Obs<Str>,
    pending: RefCell<Option<Timer>>,
}

rx::store!(pub fn screen_reader_announcements() -> ScreenReaderAnnouncementsStore = ScreenReaderAnnouncementsStore::default(););

impl ScreenReaderAnnouncementsStore {
    pub fn message(&self) -> Str {
        self.message.get()
    }

    pub fn announce(&'static self, text: Str) {
        if text.is_empty() {
            return;
        }
        self.message.set(Str::default());
        let timer = Timer::after(ANNOUNCEMENT_RESET_DELAY_MS, move || self.message.set(text));
        self.pending.replace(Some(timer));
    }
}
