// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/DropIndicator.tsx

use css::DropIndicator as styles;
use view::prelude::*;

/// The line that shows where something would be dropped.
#[component]
pub fn DropIndicator(bottom: bool, is_valid: bool) -> Node {
    let place = if bottom { styles::dropIndicatorBottom } else { styles::dropIndicatorTop };
    let valid = if is_valid { styles::dropIndicatorValid } else { styles::dropIndicatorInvalid };
    jsx! { <div className={cx![styles::dropIndicator, place, valid]} data-flx="app.drop-indicator.drop-indicator" /> }
}
