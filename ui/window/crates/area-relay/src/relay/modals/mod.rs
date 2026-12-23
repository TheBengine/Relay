// SPDX-License-Identifier: AGPL-3.0-or-later

//! The dialogs only Relay has.

mod flow_modal;
mod typed_confirm_modal;

pub use flow_modal::FlowModal;
pub use typed_confirm_modal::{Typed, TypedConfirmModal};

/// Whether any window lies over the page.
pub fn is_any_open() -> bool {
    ui::commands::modal_commands::has_modal_open()
}
