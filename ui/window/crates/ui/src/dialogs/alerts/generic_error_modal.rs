// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/GenericErrorModal.tsx

use crate::dialogs::ConfirmModal;
use host::http::with_relay_reason;
use view::prelude::*;

/// Says Relay's reason in place of a message that gives none.
#[component]
pub fn GenericErrorModal(title: Str, message: Node) -> Node {
    // The reason of when it opened, not of later.
    let text = if let Node::Text(text) = &message { Some(text.clone()) } else { None };
    let said = use_memo(text.clone(), || text.map(with_relay_reason));
    let description = said.map_or(message, Node::Text);
    jsx! { <ConfirmModal title={title} description={description} /> }
}
