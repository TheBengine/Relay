// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/LeaveConfirmModal.tsx. Left out: "delete my messages", which Relay does not have

use base::tr;
use host::http::Error;
use host::log::Logger;
use state::slots::{self, ErrorDialog, Toast};
use std::future::Future;
use std::pin::Pin;
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use view::prelude::*;

const LOG: Logger = Logger::new("LeaveConfirmModal");

pub type Leaving = Pin<Box<dyn Future<Output = Result<(), Error>>>>;

/// `error_modal` tells why it did not work.
#[component]
pub fn LeaveConfirmModal(
    title: Str,
    body: Node,
    extra_switches: Node,
    on_leave: Callback<(), Leaving>,
    error_modal: Callback<(), ErrorDialog>,
    toast_text: Str,
    confirm_label: Option<Str>,
    #[rest] rest: Attrs,
) -> Node {
    let submitting = use_state(|| false);
    let initial_focus = use_ref(|| None::<HtmlElement>);
    let confirm = move || {
        submitting.set(true);
        let (work, toast_text, error_modal) = (on_leave.run(), toast_text.clone(), error_modal.clone());
        view::spawn(async move {
            let result = work.await;
            submitting.set(false);
            match result {
                Ok(()) => {
                    slots::TOAST.call(Toast { kind: "success", text: toast_text });
                    modal_commands::pop();
                }
                Err(error) => {
                    LOG.error(format!("Failed to leave conversation: {error}"));
                    modal_commands::pop();
                    view::queue_microtask(move || slots::ERROR_DIALOG.call(error_modal.run()));
                }
            }
        });
    };
    jsx! {
        <modal::Root size={ModalSize::Small} initialFocusRef={initial_focus} centered {..rest}>
            <modal::Header title={title.clone()} data-flx="guild.leave-confirm-modal.modal-header" />
            <modal::Content data-flx="guild.leave-confirm-modal.modal-content">
                <modal::ContentLayout data-flx="guild.leave-confirm-modal.modal-content-layout">
                    <modal::Description data-flx="guild.leave-confirm-modal.modal-description">{body}</modal::Description>
                    {extra_switches}
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="guild.leave-confirm-modal.modal-footer">
                <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary} data-flx="guild.leave-confirm-modal.button.pop">
                    {tr!("Cancel")}
                </Button>
                <Button onClick={confirm} submitting={submitting.get()} variant={ButtonVariant::Danger} ref={initial_focus}
                    data-flx="guild.leave-confirm-modal.button.confirm">
                    {confirm_label.unwrap_or(title)}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
