// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/GenericErrorModalCommands.tsx

use super::GenericErrorModal;
use crate::commands::modal_commands::{self, modal};
use crate::state::ModalRender;
use base::texts;
use view::prelude::*;

fn generic_error_modal(title: Option<Str>, message: impl IntoNode) -> ModalRender {
    let (title, message) = (title.unwrap_or(texts::SOMETHING_WENT_WRONG.into()), message.into_node());
    modal(move || jsx! { <GenericErrorModal title={&title} message={&message} /> })
}

/// Without a title it is "Something went wrong".
pub fn show_generic_error_modal(title: Option<Str>, message: impl IntoNode) {
    modal_commands::push(generic_error_modal(title, message));
}

/// `defer: true`: after what is happening now, such as another window closing.
pub fn show_generic_error_modal_later(title: Option<Str>, message: impl IntoNode) {
    let window = generic_error_modal(title, message);
    view::set_timeout(0, move || modal_commands::push(window));
}

pub fn show_generic_error_modal_in_portal(title: Option<Str>, message: impl IntoNode, portal_host: HtmlElement) {
    if portal_host.is_connected() {
        modal_commands::push_to_portal_host(generic_error_modal(title, message), portal_host);
    }
}
