// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/media_modal/MediaRotationMath.ts

const FULL: i32 = 360;
pub const STEP: i32 = 90;

pub fn is_default(degrees: i32) -> bool {
    degrees.rem_euclid(FULL) == 0
}

pub fn is_sideways(degrees: i32) -> bool {
    matches!(degrees.rem_euclid(FULL), 90 | 270)
}

/// The upright position that is the shortest turn away.
pub fn nearest_default(degrees: i32) -> i32 {
    let turned = degrees.rem_euclid(FULL);
    if turned <= FULL / 2 { degrees - turned } else { degrees + FULL - turned }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_back_the_short_way() {
        assert_eq!([0, 90, 180, 270, 450, -90, -180].map(nearest_default), [0, 0, 0, 360, 360, 0, -360]);
        assert!(is_sideways(-90) && is_sideways(450) && !is_sideways(180) && is_default(-720));
    }
}
