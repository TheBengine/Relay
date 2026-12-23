// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/tooltip/TooltipHandoff.ts

use crate::utils::js::now;
use std::cell::Cell;

const GRACE_MS: f64 = 300.0;

thread_local! {
    static OPEN: Cell<u32> = const { Cell::new(0) };
    static WARM_UNTIL: Cell<f64> = const { Cell::new(0.0) };
}

/// Answers what to call when it closes; an effect can answer that directly.
pub fn mark_tooltip_open() -> impl FnOnce() + 'static {
    OPEN.set(OPEN.get() + 1);
    WARM_UNTIL.set(0.0);
    || {
        OPEN.set(OPEN.get().saturating_sub(1));
        if OPEN.get() == 0 {
            WARM_UNTIL.set(now() + GRACE_MS);
        }
    }
}

/// One is open or was a moment ago: the next one comes without waiting.
pub fn is_tooltip_handoff_warm() -> bool {
    OPEN.get() > 0 || now() < WARM_UNTIL.get()
}
