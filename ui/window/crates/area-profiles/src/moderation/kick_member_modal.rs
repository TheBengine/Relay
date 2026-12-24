// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/moderation/components/modals/KickMemberModal.tsx

use super::{show_failure, tag_of};
use base::{tr, Id};
use state::member::guild_member_commands;
use state::User;
use std::rc::Rc;
use ui::commands::toast_commands;
use ui::dialogs::ConfirmModal;
use ui::utils::work;
use ui::{ButtonVariant, Trans};
use view::prelude::*;

#[component]
pub fn KickMemberModal(guild_id: Id, target_user: Rc<User>) -> Node {
    let user_id = target_user.id;
    let tag = tag_of(&target_user);
    let kick = with!((tag) move |_: bool| work(with!((tag) async move {
        match guild_member_commands::kick(guild_id, user_id, None).await {
            Ok(()) => {
                toast_commands::brief_success(tr!("Kicked {targetUserTag} from the community", targetUserTag = tag));
            }
            Err(_) => show_failure(tr!("Failed to kick member. Try again."), true),
        }
    })));
    let description = jsx! {
        <div data-flx="moderation.kick-member-modal.div">
            <Trans>"Are you sure you want to kick "</Trans>
            <strong data-flx="moderation.kick-member-modal.strong"><Trans>{tag}</Trans></strong>
            <Trans>" from the community? They will be able to rejoin with a new invite."</Trans>
        </div>
    };
    jsx! {
        <ConfirmModal
            title={tr!("Kick member")}
            description={description}
            primaryText={tr!("Kick")}
            primaryVariant={ButtonVariant::Danger}
            secondaryText={tr!("Cancel")}
            onPrimary={kick}
        />
    }
}
