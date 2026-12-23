// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/OverlayStack.ts

//! The z-index of windows, menus and viewers, in the order in which they opened.

use std::cell::Cell;

pub const OVERLAY_STACK_BASE_Z_INDEX: i32 = 10_000;
const ABOVE_OVERLAY_BASE_Z_INDEX: i32 = 41_000;
const Z_INDEX_INCREMENT: i32 = 10;

rx::store!(pub fn overlay_stack() -> OverlayStack = OverlayStack::default(););

#[derive(Default)]
pub struct OverlayStack {
    counter: Cell<u32>,
    sequence: Cell<i32>,
    above_overlay_base_depth: Cell<u32>,
}

impl OverlayStack {
    pub fn acquire(&self) -> i32 {
        let z_index = self.peek();
        self.sequence.set(self.sequence.get() + 1);
        self.counter.set(self.counter.get() + 1);
        z_index
    }

    pub fn release(&self) {
        if self.counter.get() == 0 {
            return;
        }
        self.counter.set(self.counter.get() - 1);
        if self.counter.get() == 0 {
            self.sequence.set(0);
        }
    }

    pub fn peek(&self) -> i32 {
        let above = self.above_overlay_base_depth.get() > 0;
        let base = if above { ABOVE_OVERLAY_BASE_Z_INDEX } else { OVERLAY_STACK_BASE_Z_INDEX };
        base + self.sequence.get() * Z_INDEX_INCREMENT
    }

    /// Until the answer runs, what opens lies above everything of before.
    pub fn enable_above_overlay_base(&'static self) -> impl FnOnce() {
        self.above_overlay_base_depth.set(self.above_overlay_base_depth.get() + 1);
        move || {
            self.above_overlay_base_depth.set(self.above_overlay_base_depth.get().saturating_sub(1));
            if self.counter.get() == 0 {
                self.sequence.set(0);
            }
        }
    }
}
