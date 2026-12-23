// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/relationship/utils/RelationshipActionUtils.tsx and components/alerts/RelationshipErrorModalUtils.tsx

use base::{tr, Id};
use state::relationship::relationship_commands;
use state::user::nickname_utils::{get_nickname, NameScope};
use state::User;
use ui::commands::modal_commands::{self, modal};
use ui::dialogs::alerts::show_generic_error_modal;
use ui::dialogs::ConfirmModal;
use ui::utils::work;
use view::prelude::*;

async fn unblock_user(user_id: Id) {
    if let Err(error) = relationship_commands::remove_relationship(user_id).await {
        let message = error.message.clone().filter(|message| !message.is_empty());
        show_generic_error_modal(
            Some(tr!("Couldn't unblock user")),
            message.unwrap_or_else(|| tr!("Couldn't unblock this user. Try again.")),
        );
    }
}

/// `bypass_confirm`: Shift was held, so it is done at once.
pub fn show_unblock_user_confirmation(user: &User, bypass_confirm: bool) {
    let user_id = user.id;
    if bypass_confirm {
        view::spawn(unblock_user(user_id));
        return;
    }
    let description = tr!("Unblock {userName}?", userName = rx::untracked(|| get_nickname(user, NameScope::NoGuild, None)));
    modal_commands::push(modal(move || jsx! {
        <ConfirmModal title={tr!("Unblock user")} description={&description} primaryText={tr!("Unblock")}
            onPrimary={move |_: bool| work(unblock_user(user_id))} showShiftBypassConfirmationTip />
    }));
}
