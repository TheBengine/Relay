// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/popout_window/MirroredDocumentPortal.tsx

//! What a window or frame of its own draws besides its contents: masks, dialogs, popups, menus and messages.

use crate::action_menu::context_menu::ContextMenu;
use crate::components::svg_masks::SVGMasks;
use crate::dialogs::ModalStack;
use crate::toast::Toasts;
use ui_base::popover::Popouts;
use ui_base::popout_window::set_layers_of_document;
use ui_base::state::layer_manager;
use view::prelude::*;

/// Once at the start.
pub fn register() {
    set_layers_of_document(
        |_| jsx! { <SVGMasks /> },
        |document| {
            let document = document.clone();
            jsx! {
                <>
                    <ModalStack ownerDocument={document.clone()} />
                    <Popouts ownerDocument={document.clone()} />
                    <ContextMenu ownerDocument={document.clone()} />
                    <Toasts ownerDocument={document} />
                </>
            }
        },
        |document| {
            let escape = layer_manager().observe_document(document);
            Cleanup::new(move || drop(escape))
        },
    );
}
