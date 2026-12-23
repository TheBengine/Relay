// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/accessibility/state/ScreenReader.ts, state/ScreenReaderAnnouncements.ts
// and components/ScreenReaderAnnouncer.tsx

use css::ScreenReaderAnnouncer as styles;
use std::cell::RefCell;
use view::prelude::*;

const ANNOUNCEMENT_RESET_DELAY_MS: i32 = 100;

rx::store!(fn native_active() -> Obs<bool> = Obs::new(false););
rx::store!(fn message() -> Obs<Str> = Obs::new(Str::EMPTY););

/// Whether the system says a screen reader runs. Only a program around the page can know; it calls [`set_native_screen_reader_active`].
pub fn native_screen_reader_active() -> bool {
    native_active().get()
}
pub fn set_native_screen_reader_active(active: bool) {
    native_active().set(active);
}

/// Has a screen reader say this. Empty first, so that the same text twice is heard twice.
pub fn announce(text: impl Into<Str>) {
    thread_local! {
        static PENDING: RefCell<Option<Timer>> = const { RefCell::new(None) };
    }
    let text = text.into();
    if text.is_empty() {
        return;
    }
    message().set(Str::EMPTY);
    let timer = Timer::after(ANNOUNCEMENT_RESET_DELAY_MS, move || {
        message().set(text);
        // The timer is running: it can go only after this.
        let done = PENDING.take();
        view::queue_microtask(move || drop(done));
    });
    PENDING.set(Some(timer));
}

#[component]
pub fn ScreenReaderAnnouncer() -> Node {
    jsx! {
        <span className={styles::srOnly} aria-live="polite" aria-atomic={true} data-flx="accessibility.screen-reader-announcer">
            {message().get()}
        </span>
    }
}
