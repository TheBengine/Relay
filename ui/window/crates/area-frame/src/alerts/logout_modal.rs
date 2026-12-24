// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/components/LogoutModal.tsx

// Without the two texts for unclaimed accounts, which Relay does not have.

use base::{texts, tr};
use ui::commands::modal_commands;
use ui::dialogs::ConfirmModal;
use ui::utils::work;
use ui::Trans;
use view::prelude::*;

#[component]
pub fn LogoutModal() -> Node {
    jsx! {
        <ConfirmModal title={tr!("Sign out?")} description={jsx! { <Trans>"You can sign back in at any time."</Trans> }}
            primaryText={tr!(texts::SIGN_OUT)} secondaryText={tr!("Stay signed in")}
            onPrimary={|_: bool| work(host::session::session().logout(true))} />
    }
}

pub fn open_logout(_: ()) {
    modal_commands::push(modal_commands::modal(|| jsx! { <LogoutModal /> }));
}
