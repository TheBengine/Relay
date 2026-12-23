// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/components/LogoutModal.tsx

// Without the two texts for unclaimed accounts, which Relay does not have.

use crate::awaiting::user_area::{logout, ConfirmModal};
use base::{texts, tr};
use view::prelude::*;

#[component]
pub fn LogoutModal() -> Node {
    jsx! {
        <ConfirmModal title={tr!("Sign out?")} description={tr!("You can sign back in at any time.")}
            primaryText={tr!(texts::SIGN_OUT)} secondaryText={tr!("Stay signed in")} onPrimary={logout}
            data-flx="app.logout-modal.confirm-modal" />
    }
}
