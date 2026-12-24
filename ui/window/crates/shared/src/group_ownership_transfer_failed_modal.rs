// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/GroupOwnershipTransferFailedModal.tsx

use base::tr;
use ui::dialogs::alerts::show_generic_error_modal_later;
use ui::Trans;
use view::prelude::*;

/// Comes a moment later, when what asked for it is done.
pub fn show_ownership_transfer_failed(name: Str) {
    let message = jsx! {
        <>
            <Trans>"Ownership could not be transferred to "</Trans>
            <strong data-flx="guild.group-ownership-transfer-failed-modal.strong">{name}</strong>
            <Trans>" at this time."</Trans>
        </>
    };
    show_generic_error_modal_later(Some(tr!("Failed to transfer ownership")), message);
}
