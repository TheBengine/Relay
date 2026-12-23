// SPDX-License-Identifier: AGPL-3.0-or-later

mod ban_details_modal;
mod ban_member_modal;
mod kick_member_modal;
mod remove_timeout_modal;
mod timeout_member_modal;

pub use ban_member_modal::BanMemberModal;
pub use kick_member_modal::KickMemberModal;
pub use remove_timeout_modal::RemoveTimeoutModal;
pub use timeout_member_modal::TimeoutMemberModal;

use base::tr;
use state::user::nickname_utils::format_tag_for_streamer_mode;
use state::{slots, User};
use ui::commands::modal_commands::{self, modal};
use ui::dialogs::alerts::{show_generic_error_modal, show_generic_error_modal_later};
use ui::Trans;
use view::prelude::*;

pub fn register() {
    slots::BAN_DETAILS.fill(|(ban, on_revoke)| {
        modal_commands::push(modal(move || jsx! { <ban_details_modal::BanDetailsModal ban={&ban} onRevoke={&on_revoke} /> }));
    });
}

fn tag_of(user: &User) -> Str {
    format_tag_for_streamer_mode(&user.tag())
}

/// `later`: after the window that asked has closed.
fn show_failure(message: Str, later: bool) {
    let title = Some(tr!("Something went wrong"));
    let message = jsx! { <Trans>{message}</Trans> };
    if later {
        show_generic_error_modal_later(title, message);
    } else {
        show_generic_error_modal(title, message);
    }
}
