// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/moderation/components/modals/BanMemberModal.tsx

//! A ban in Relay has no duration, no clean-up of messages and no reason, and the picture is only on Fluxer's own instance.

use super::{show_failure, tag_of};
use base::{tr, Id};
use css::BanMemberModal as styles;
use state::guild::guild_commands;
use state::User;
use std::rc::Rc;
use ui::commands::{modal_commands, toast_commands};
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

const DEFAULT_BAN_DELETE_MESSAGE_SECONDS: u32 = 60 * 60 * 24;

#[component]
pub fn BanMemberModal(guild_id: Id, target_user: Rc<User>) -> Node {
    let user_id = target_user.id;
    let is_banning = use_state(|| false);
    let tag = tag_of(&target_user);
    let ban = with!((tag) move || {
        is_banning.set(true);
        view::spawn(with!((tag) async move {
            let done = guild_commands::ban_member(guild_id, user_id, Some(DEFAULT_BAN_DELETE_MESSAGE_SECONDS), None, Some(0)).await;
            match done {
                Ok(()) => {
                    toast_commands::brief_success(tr!("Banned {targetUserTag} from the community", targetUserTag = tag));
                    modal_commands::pop();
                }
                Err(_) => show_failure(tr!("Failed to ban member. Try again."), false),
            }
            is_banning.set(false);
        }));
    });
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx="moderation.ban-member-modal.modal-root">
            <modal::Header title={tr!("Ban {tag}", tag = tag)} data-flx="moderation.ban-member-modal.modal-header" />
            <modal::Content data-flx="moderation.ban-member-modal.modal-content">
                <div className={styles::content} data-flx="moderation.ban-member-modal.content">
                    <p data-flx="moderation.ban-member-modal.relay-ban-hint">
                        <Trans>{tr!("They are removed from this community and cannot come back until you lift the ban.")}</Trans>
                    </p>
                </div>
            </modal::Content>
            <modal::Footer data-flx="moderation.ban-member-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={|| modal_commands::pop()} disabled={is_banning.get()}
                    data-flx="moderation.ban-member-modal.button.pop">
                    <Trans>{tr!("Cancel")}</Trans>
                </Button>
                <Button variant={ButtonVariant::Danger} onClick={ban} disabled={is_banning.get()}
                    data-flx="moderation.ban-member-modal.button.ban">
                    <Trans>{tr!("Ban member")}</Trans>
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
