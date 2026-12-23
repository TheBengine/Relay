// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/FeatureTemporarilyDisabledModal.tsx

use super::GenericErrorModal;
use base::tr;
use view::prelude::*;

#[component]
pub fn FeatureTemporarilyDisabledModal() -> Node {
    jsx! { <GenericErrorModal title={tr!("Feature temporarily disabled")} message={tr!("This feature is paused. Try again later.")} /> }
}
