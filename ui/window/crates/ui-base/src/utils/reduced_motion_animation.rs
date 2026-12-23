// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/utils/ReducedMotionAnimation.ts

use crate::motion::{Target, Transition};
use crate::target;

#[derive(Clone, PartialEq, Debug)]
pub struct MotionAnimation {
    pub initial: Target,
    pub animate: Target,
    pub exit: Target,
    pub transition: Transition,
}

/// `getReducedMotionProps`: with less motion it stands still at the end from the start.
pub fn reduced_motion_props(animation: MotionAnimation, prefers_reduced_motion: bool) -> MotionAnimation {
    if !prefers_reduced_motion {
        return animation;
    }
    let end = animation.animate;
    MotionAnimation { initial: end.clone(), exit: end.clone(), animate: end, transition: Transition::none() }
}

/// `TOOLTIP_MOTION`.
pub fn tooltip_motion() -> MotionAnimation {
    MotionAnimation {
        initial: target! { "opacity" => 0, "scale" => 0.98 },
        animate: target! { "opacity" => 1, "scale" => 1 },
        exit: target! { "opacity" => 0, "scale" => 0.98 },
        transition: Transition::new().of("opacity", Transition::tween(0.1)).of("scale", Transition::spring(500.0, 25.0)),
    }
}
