// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ThreadPanelWidth.ts

use host::storage::persist;
use rx::Obs;
use std::sync::Once;

const THREAD_PANEL_MIN_WIDTH: f64 = 360.0;
const THREAD_PANEL_MAX_WIDTH: f64 = 900.0;
const THREAD_PANEL_DEFAULT_WIDTH: f64 = 450.0;

pub struct ThreadPanelWidthStore {
    width: Obs<f64>,
}
rx::store!(pub fn thread_panel_width() -> ThreadPanelWidthStore = ThreadPanelWidthStore { width: Obs::new(THREAD_PANEL_DEFAULT_WIDTH) };);

impl ThreadPanelWidthStore {
    pub fn width(&self) -> f64 {
        self.width.get()
    }
    pub fn set_width(&self, width: f64) {
        self.width.set(width.clamp(THREAD_PANEL_MIN_WIDTH, THREAD_PANEL_MAX_WIDTH).round());
    }
}

/// Before the panel is drawn for the first time.
pub fn start() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| persist("ThreadPanelWidth").field("width", &thread_panel_width().width).start());
}
