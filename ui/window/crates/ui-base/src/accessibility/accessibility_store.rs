// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/accessibility/state/Accessibility.ts

use view::prelude::*;

rx::store!(pub fn accessibility() -> Accessibility = Accessibility::default(););

#[derive(Default)]
pub struct Accessibility {
    reduced_motion: Obs<bool>,
}

impl Accessibility {
    /// `Accessibility.useReducedMotion`.
    pub fn use_reduced_motion(&self) -> bool {
        self.reduced_motion.get()
    }

    /// `Accessibility.useSmoothScrolling`.
    pub fn use_smooth_scrolling(&self) -> bool {
        !self.use_reduced_motion()
    }
}
