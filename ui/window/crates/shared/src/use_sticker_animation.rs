// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/hooks/useStickerAnimation.ts

use crate::use_should_animate::{use_should_animate, ShouldAnimateKind};
use view::prelude::*;

/// Whether a sticker moves, and what its element tells when somebody points at it or leaves it.
/// `is_interacting`: when the caller knows that itself.
pub fn use_sticker_animation(
    respect_user_settings: bool,
    is_interacting: Option<bool>,
    is_animated: bool,
) -> (bool, Callback<bool>) {
    let interacting = use_state(|| false);
    let is_touched = !respect_user_settings || is_interacting.unwrap_or_else(|| interacting.get());
    let should_animate = use_should_animate(ShouldAnimateKind::Sticker, is_animated, is_touched, is_touched);
    (should_animate, use_callback((), move |is_over: bool| interacting.set(is_over)))
}
