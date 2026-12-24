// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/poll/CreatePollModal.tsx

use super::poll_form::PollForm;
use super::use_poll_draft::use_poll_draft;
use base::constants::poll_constants::POLL_CHANNEL_TYPES;
use base::{texts, tr, Permissions};
use state::messaging::polls_rollout::polls_rollout;
use state::slots::OutgoingMessage;
use state::{permission, Channel};
use ui::commands::modal_commands;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use view::prelude::*;

/// `canCreatePolls` of `LexicalChannelTextareaContent.tsx`.
pub fn can_create_polls(channel: &Channel) -> bool {
    polls_rollout().is_active_in(channel.guild_id)
        && POLL_CHANNEL_TYPES.contains(&channel.kind)
        && !channel.is_personal_notes()
        && (channel.is_private() || permission().can(Permissions::SEND_POLLS, channel))
}

#[component]
pub fn CreatePollModal(on_submit: Callback<OutgoingMessage, bool>) -> Node {
    let draft = use_poll_draft();
    let question = use_ref(|| None::<HtmlElement>);
    let submit = move || {
        let Some(poll) = draft.build_request() else { return };
        if on_submit.call(OutgoingMessage { poll: Some(poll), beside_the_draft: true, ..Default::default() }) {
            modal_commands::pop();
        }
    };
    jsx! {
        <modal::Root size={ModalSize::Small} initialFocusRef={question} data-flx="messaging.create-poll-modal.modal-root">
            <modal::Header title={tr!("Create a poll")} data-flx="messaging.create-poll-modal.modal-header" />
            <modal::Content data-flx="messaging.create-poll-modal.modal-content">
                <PollForm draft={draft} question_ref={question} />
            </modal::Content>
            <modal::Footer data-flx="messaging.create-poll-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={|| modal_commands::pop()} data-flx="messaging.create-poll-modal.button.cancel">
                    {tr!(texts::CANCEL)}
                </Button>
                <Button variant={ButtonVariant::Primary} onClick={submit} data-flx="messaging.create-poll-modal.button.submit">
                    {tr!("Post")}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
