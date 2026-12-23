// SPDX-License-Identifier: AGPL-3.0-or-later

//! The dialogs only Relay has.

mod flow_modal;
mod group_invitations_modal;
mod squads_modal;
mod typed_confirm_modal;
mod verify_security_code_modal;

pub use flow_modal::FlowModal;
pub use group_invitations_modal::GroupInvitationsModal;
pub use squads_modal::SquadsModal;
pub use typed_confirm_modal::{Typed, TypedConfirmModal};

/// Whether any window lies over the page.
pub fn is_any_open() -> bool {
    ui::commands::modal_commands::has_modal_open()
}
pub use verify_security_code_modal::VerifySecurityCodeModal;
