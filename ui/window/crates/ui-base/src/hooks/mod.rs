// SPDX-License-Identifier: AGPL-3.0-or-later

//! Hooks that several areas share.

pub mod swipe_velocity;
mod use_anti_shift_floating;
pub mod use_pressable;
mod use_prefers_reduced_motion;

pub use use_anti_shift_floating::*;
pub use use_prefers_reduced_motion::use_prefers_reduced_motion;
