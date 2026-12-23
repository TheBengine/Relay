// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/LeaveConfirmModal.tsx

// Without the switch "Delete my messages": Relay keeps them (`relayOffers('delete_my_messages')`).

use super::awaiting::{show_generic_error_modal_later, toast_success};
use base::tr;
use host::http::Error;
use host::log::Logger;
use std::future::Future;
use std::pin::Pin;
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use view::prelude::*;

const LOGGER: Logger = Logger::new("LeaveConfirmModal");

pub type Leaving = Pin<Box<dyn Future<Output = Result<(), Error>>>>;

/// `error`: title and text of what is shown when it does not work.
#[component]
pub fn LeaveConfirmModal(
    title: Str,
    body: Node,
    extra_switches: Node,
    on_leave: Callback<(), Leaving>,
    error: (Str, Str),
    toast_text: Str,
    data_flx: &'static str,
    /// The button's words when they differ from the title.
    confirm_label: Option<Str>,
) -> Node {
    let submitting = use_state(|| false);
    let initial_focus = use_ref(|| None::<HtmlElement>);
    let confirm = move || {
        submitting.set(true);
        let (error, toast_text) = (error.clone(), toast_text.clone());
        let leaving = on_leave.call(());
        view::spawn(async move {
            match leaving.await {
                Ok(()) => {
                    toast_success(toast_text);
                    modal_commands::pop();
                }
                Err(why) => {
                    LOGGER.error(format!("Failed to leave conversation: {why}"));
                    modal_commands::pop();
                    show_generic_error_modal_later(error.0, error.1);
                }
            }
            submitting.set(false);
        });
    };
    jsx! {
        <modal::Root size={ModalSize::Small} initialFocusRef={initial_focus} centered={true} data-flx={data_flx}>
            <modal::Header title={title.clone()} data-flx="guild.leave-confirm-modal.modal-header" />
            <modal::Content data-flx="guild.leave-confirm-modal.modal-content">
                <modal::ContentLayout data-flx="guild.leave-confirm-modal.modal-content-layout">
                    <modal::Description data-flx="guild.leave-confirm-modal.modal-description">{body}</modal::Description>
                    {extra_switches}
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer data-flx="guild.leave-confirm-modal.modal-footer">
                <Button onClick={|| modal_commands::pop()} variant={ButtonVariant::Secondary} data-flx="guild.leave-confirm-modal.button.pop">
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
