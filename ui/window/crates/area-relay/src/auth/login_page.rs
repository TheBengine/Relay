// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/auth/components/pages/LoginPage.tsx

use base::tr;
use crate::relay::screens::RelayAccountStart;
use ui::stepped_carousel::SteppedCarousel;
use view::prelude::*;

/// Only Relay's own start screen stands in the card, so there is one step.
#[component]
pub fn LoginPage() -> Node {
    state::slots::USE_DOCUMENT_TITLE.call(vec![tr!("Sign in")]);
    jsx! {
        <SteppedCarousel step="default" steps={vec!["default".into(), "mfa".into()]} focusOnStepChange ariaLabel="Sign in" data-flx="auth.login-page.container-carousel">
            <RelayAccountStart />
        </SteppedCarousel>
    }
}
