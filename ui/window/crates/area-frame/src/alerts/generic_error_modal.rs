// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/GenericErrorModal.tsx

use crate::awaiting::user_area::ConfirmModal;
use host::http::with_relay_reason;
use view::prelude::*;

#[component]
pub fn GenericErrorModal(title: Str, message: Str, data_flx: Option<Str>) -> Node {
    // Relay's reason as it was when the dialog opened.
    let description = use_memo(message.clone(), || with_relay_reason(message.clone()));
    jsx! {
        <ConfirmModal title={title} description={description}
            data-flx={data_flx.unwrap_or(Str::Static("app.generic-error-modal.confirm-modal"))} />
    }
}
