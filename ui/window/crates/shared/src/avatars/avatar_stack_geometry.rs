// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/avatars/AvatarStackGeometry.ts

use ui_base::theme::rem_from_px;
use view::prelude::*;

pub const AVATAR_STACK_DEFAULT_SIZE_PX: u32 = 28;
pub const AVATAR_STACK_DEFAULT_MAX_VISIBLE: usize = 3;
const AVATAR_STACK_OVERLAP_RATIO: f64 = -0.35;
const AVATAR_STACK_OUTLINE_RATIO: f64 = 0.05;
const AVATAR_STACK_MIN_OUTLINE_PX: f64 = 1.0;
const AVATAR_STACK_MAX_OUTLINE_PX: f64 = 3.0;

pub struct AvatarStackGeometry {
    pub size_rem: Str,
    pub overlap_rem: Str,
    pub outline_rem: Str,
    pub step_rem: Str,
}

/// `Math.round`
fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}
fn outline_px(size_px: f64) -> f64 {
    round(size_px * AVATAR_STACK_OUTLINE_RATIO).clamp(AVATAR_STACK_MIN_OUTLINE_PX, AVATAR_STACK_MAX_OUTLINE_PX)
}
fn overlap_px(size_px: f64, overlap_px: Option<f64>) -> f64 {
    overlap_px.unwrap_or_else(|| round(AVATAR_STACK_OVERLAP_RATIO * size_px))
}

pub fn resolve_avatar_stack_geometry(size_px: u32, overlap: Option<f64>) -> AvatarStackGeometry {
    let size_px = f64::from(size_px);
    let overlap = overlap_px(size_px, overlap);
    AvatarStackGeometry {
        size_rem: rem_from_px(size_px),
        overlap_rem: rem_from_px(overlap),
        outline_rem: rem_from_px(outline_px(size_px)),
        step_rem: rem_from_px(size_px + overlap),
    }
}

pub fn resolve_avatar_stack_width_rem(total_count: usize, size_px: u32, max_visible: usize, overlap: Option<f64>) -> Str {
    let size_px = f64::from(size_px);
    let columns = total_count.min(max_visible) + usize::from(total_count > max_visible);
    let step_px = size_px + overlap_px(size_px, overlap);
    rem_from_px(size_px + columns.saturating_sub(1) as f64 * step_px + outline_px(size_px))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_wide_as_what_it_shows() {
        let of = resolve_avatar_stack_geometry(28, None);
        assert_eq!([of.size_rem, of.overlap_rem, of.outline_rem, of.step_rem].map(|rem| rem.to_string()), ["1.75rem", "-0.625rem", "0.0625rem", "1.125rem"]);
        assert_eq!(resolve_avatar_stack_width_rem(0, 32, 3, Some(-8.0)), "2.125rem");
        assert_eq!(resolve_avatar_stack_width_rem(5, 32, 3, Some(-8.0)), "6.625rem");
    }
}
