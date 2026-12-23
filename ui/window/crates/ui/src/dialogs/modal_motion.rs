// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/ModalMotion.ts

use ui_base::motion::{Ease, Target, Transition};
use ui_base::target;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ModalTransitionPreset {
    #[default]
    Default,
    Instant,
    Quick,
    ProfileSlide,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ModalBackdropTone {
    #[default]
    Default,
    Strong,
}

pub(super) struct MotionSpec {
    pub initial: Target,
    pub animate: Target,
    pub exit: Target,
    pub transition: Transition,
}

const QUICK_SURFACE_OFFSET: f64 = 0.98;

fn quick() -> Transition {
    Transition::tween(0.12).ease(Ease::EaseOut)
}

pub(super) fn resolve_modal_motion_spec(preset: ModalTransitionPreset, reduced_motion: bool) -> MotionSpec {
    let settled = target! { "opacity" => 1, "scale" => 1 };
    let scaled = |scale: f64, transition: Transition| {
        let small = target! { "opacity" => 0, "scale" => scale };
        MotionSpec { initial: small.clone(), animate: settled.clone(), exit: small, transition }
    };
    match preset {
        ModalTransitionPreset::Instant => {
            MotionSpec { initial: settled.clone(), animate: settled.clone(), exit: settled.clone(), transition: Transition::none() }
        }
        _ if reduced_motion => MotionSpec {
            initial: target! { "opacity" => 0 },
            animate: target! { "opacity" => 1 },
            exit: target! { "opacity" => 0 },
            transition: Transition::none(),
        },
        ModalTransitionPreset::Quick => scaled(QUICK_SURFACE_OFFSET, quick()),
        ModalTransitionPreset::ProfileSlide => MotionSpec {
            initial: target! { "opacity" => 0, "x" => 14 },
            animate: target! { "opacity" => 1, "x" => 0 },
            exit: target! { "opacity" => 0, "x" => 14 },
            transition: Transition::tween(0.14).ease(Ease::EaseOut),
        },
        ModalTransitionPreset::Default => scaled(0.95, Transition::spring(400.0, 30.0).mass(0.8)),
    }
}

pub(super) fn resolve_modal_backdrop_motion_spec(
    preset: ModalTransitionPreset,
    reduced_motion: bool,
    tone: ModalBackdropTone,
) -> MotionSpec {
    let resting = if tone == ModalBackdropTone::Strong { 0.92 } else { 0.85 };
    let instant = preset == ModalTransitionPreset::Instant;
    MotionSpec {
        initial: target! { "opacity" => if instant { resting } else { 0.0 } },
        animate: target! { "opacity" => resting },
        exit: target! { "opacity" => 0 },
        transition: match preset {
            _ if reduced_motion => Transition::none(),
            ModalTransitionPreset::Instant => Transition::spring(1000.0, 48.0).mass(1.0),
            ModalTransitionPreset::Quick => quick(),
            _ => Transition::tween(0.2),
        },
    }
}
