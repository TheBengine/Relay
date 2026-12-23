// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/OverlayStack.ts

use view::prelude::*;

pub const OVERLAY_STACK_BASE_Z_INDEX: i32 = 10000;
const ABOVE_OVERLAY_BASE_Z_INDEX: i32 = 41000;
const INCREMENT: i32 = 10;

rx::store!(pub fn overlay_stack() -> OverlayStack = OverlayStack::default(););

/// Which `z-index` the next window or menu gets: above all that are open.
#[derive(Default)]
pub struct OverlayStack {
    counter: Obs<i32>,
    sequence: Obs<i32>,
    above_base: Obs<i32>,
}

impl OverlayStack {
    /// Each one is given back with [`OverlayStack::release`].
    pub fn acquire(&self) -> i32 {
        batch(|| {
            let z_index = untracked(|| self.peek());
            self.sequence.set(self.sequence.get_untracked() + 1);
            self.counter.set(self.counter.get_untracked() + 1);
            z_index
        })
    }
    pub fn release(&self) {
        let left = self.counter.get_untracked() - 1;
        if left < 0 {
            return;
        }
        batch(|| {
            self.counter.set(left);
            if left == 0 {
                self.sequence.set(0);
            }
        });
    }
    pub fn peek(&self) -> i32 {
        let base = if self.above_base.get() > 0 { ABOVE_OVERLAY_BASE_Z_INDEX } else { OVERLAY_STACK_BASE_Z_INDEX };
        base + self.sequence.get() * INCREMENT
    }
    /// Everything opens above the overlay of a call until what it answers is called.
    pub fn enable_above_overlay_base(&'static self) -> impl FnOnce() + 'static {
        self.above_base.set(self.above_base.get_untracked() + 1);
        move || {
            batch(|| {
                self.above_base.set((self.above_base.get_untracked() - 1).max(0));
                if self.counter.get_untracked() == 0 {
                    self.sequence.set(0);
                }
            });
        }
    }
}
