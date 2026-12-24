// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/auth/components/modals/DeviceRevokeModal.tsx

use super::tabs::said;
use base::{texts, tr};
use state::auth::auth_session_commands;
use ui::commands::{modal_commands, toast_commands};
use ui::components::form::push_api_error_modal;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

#[component]
pub fn DeviceRevokeModal(session_id_hashes: Vec<Str>) -> Node {
    let is_submitting = use_state(|| false);
    let one = session_id_hashes.len() == 1;
    let title = match session_id_hashes.len() {
        0 => tr!("Sign out all other devices"),
        1 => tr!("Sign out 1 device"),
        count => tr!("Sign out {count} devices", count = count),
    };
    let confirm = move || {
        let session_id_hashes = session_id_hashes.clone();
        is_submitting.set(true);
        view::spawn(async move {
            match auth_session_commands::logout(&session_id_hashes).await {
                Ok(()) => {
                    modal_commands::pop();
                    toast_commands::brief_success(tr!("Device revoked"));
                }
                Err(error) => push_api_error_modal(&error, None),
            }
            is_submitting.set(false);
        });
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="auth.device-revoke-modal.modal-root">
            <modal::Header title={title} data-flx="auth.device-revoke-modal.modal-header" />
            <modal::Content data-flx="auth.device-revoke-modal.modal-content">
                <modal::ContentLayout data-flx="auth.device-revoke-modal.modal-content-layout">
                    <modal::Description data-flx="auth.device-revoke-modal.modal-description">
                        <Trans>
                            {"This will sign out the selected "}{if one { "device" } else { "devices" }}
                            {" from your account. You will need to sign in again on each device."}
                        </Trans>
                    </modal::Description>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="auth.device-revoke-modal.modal-footer">
                <Button onClick={move || modal_commands::pop()} variant={ButtonVariant::Secondary} data-flx="auth.device-revoke-modal.button.pop">
                    {said(texts::CANCEL)}
                </Button>
                <Button onClick={confirm} submitting={is_submitting.get()} data-flx="auth.device-revoke-modal.button.confirm">
                    {said("Continue")}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
