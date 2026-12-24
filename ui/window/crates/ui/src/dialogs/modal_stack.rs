// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/dialogs/ModalStack.tsx

use crate::state::modals;
use crate::utils::modal_stack_context::{ModalStackPlacement, MODAL_STACK_CONTEXT};
use ui_base::motion::AnimatePresence;
use ui_base::overlay::PORTAL_HOST;
use view::prelude::*;
use view::web::Document;

/// Draws the open windows of a document. Stands once in every window.
#[component]
pub fn ModalStack(owner_document: Option<Document>) -> Node {
    use_layout_effect(Always, || modals().drawn.set(modals().drawn.get() + 1));
    let ordered = modals().ordered(&owner_document.unwrap_or_else(dom::document));
    let shown = ordered.into_iter().map(|modal| {
        let place = ModalStackPlacement {
            is_stacked: true,
            stack_index: modal.stack_index,
            is_visible: modal.is_visible,
            needs_backdrop: modal.needs_backdrop,
            is_topmost: modal.is_topmost,
            restore_focus_on_close: modal.entry.restore_focus_on_close,
        };
        let window = PORTAL_HOST.provide(Some(modal.entry.portal_host.clone()), modal.entry.modal.node());
        Node::keyed_fragment(Some(modal.entry.key), vec![MODAL_STACK_CONTEXT.provide(place, window)])
    });
    jsx! { <AnimatePresence data-flx="app.modal-stack.animate-presence">{shown.collect::<Vec<_>>()}</AnimatePresence> }
}
