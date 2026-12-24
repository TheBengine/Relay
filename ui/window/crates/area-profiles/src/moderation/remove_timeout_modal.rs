// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/moderation/components/modals/RemoveTimeoutModal.tsx

use super::{show_failure, tag_of};
use base::{tr, Id};
use state::member::guild_member_commands;
use state::User;
use std::rc::Rc;
use ui::commands::{modal_commands, toast_commands};
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

#[component]
pub fn RemoveTimeoutModal(guild_id: Id, target_user: Rc<User>) -> Node {
    let user_id = target_user.id;
    let is_submitting = use_state(|| false);
    let tag = tag_of(&target_user);
    let remove = with!((tag) move || {
        is_submitting.set(true);
        view::spawn(with!((tag) async move {
            match guild_member_commands::timeout(guild_id, user_id, None, None).await {
                Ok(()) => {
                    toast_commands::brief_success(tr!("Removed timeout from {targetUserTag}", targetUserTag = tag));
                    modal_commands::pop();
                }
                Err(_) => show_failure(tr!("Failed to remove timeout. Try again."), false),
            }
            is_submitting.set(false);
        }));
    });
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx="moderation.remove-timeout-modal.modal-root">
            <modal::Header title={tr!("Remove timeout")} data-flx="moderation.remove-timeout-modal.modal-header" />
            <modal::Content data-flx="moderation.remove-timeout-modal.modal-content">
                <modal::ContentLayout data-flx="moderation.remove-timeout-modal.modal-content-layout">
                    <modal::Description data-flx="moderation.remove-timeout-modal.description">
                        <Trans>"Removing the timeout will allow "</Trans>
                        <strong data-flx="moderation.remove-timeout-modal.strong"><Trans>{tag}</Trans></strong>
                        <Trans>" to send messages, react, and join voice channels again."</Trans>
                    </modal::Description>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="moderation.remove-timeout-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={|| modal_commands::pop()} disabled={is_submitting.get()}
                    data-flx="moderation.remove-timeout-modal.button.pop">
                    <Trans>{tr!("Cancel")}</Trans>
                </Button>
                <Button variant={ButtonVariant::Danger} onClick={remove} disabled={is_submitting.get()}
                    data-flx="moderation.remove-timeout-modal.button.remove">
                    <Trans>{tr!("Remove timeout")}</Trans>
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
