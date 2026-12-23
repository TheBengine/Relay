// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/components/ThreadSettingsModal.tsx

//! A Relay thread has a name and nothing else to set.

use base::constants::thread_constants::THREAD_NAME_MAX_LENGTH;
use base::{texts, tr, Id};
use css::ChannelCreateModal as styles;
use state::channels;
use state::threads::thread_action_rules::{can_patch_thread, ThreadPatch};
use state::threads::thread_commands::{update_thread, ThreadPatchBody};
use ui::button::{Button, ButtonVariant};
use ui::commands::modal_commands;
use ui::components::form::{extract_error_message, use_form, FieldError, Form, Input, Rules};
use ui::dialogs::{modal, ModalSize};
use ui::field;
use view::prelude::*;

#[derive(Clone, PartialEq)]
struct FormInputs {
    name: String,
}

#[component]
pub fn ThreadSettingsModal(thread_id: Id) -> Node {
    let thread = channels().get_channel(thread_id);
    let name = thread.as_ref().and_then(|thread| thread.name.clone()).unwrap_or_default();
    let form = use_form(|| FormInputs { name: name.to_string() });
    let is_gone = thread.is_none();
    use_effect(is_gone, move || {
        if is_gone {
            modal_commands::pop();
        }
    });
    let submit = form.submit(with!((thread) move |data: FormInputs| {
        let thread = thread.clone();
        Box::pin(async move {
            let Some(thread) = thread else { return };
            if form.is_dirty() {
                let body = ThreadPatchBody { name: Some(data.name.trim().to_owned().into()), ..Default::default() };
                if let Err(error) = update_thread(&thread, &body).await {
                    form.set_error("name", FieldError::server(extract_error_message(&error)));
                    return;
                }
            }
            modal_commands::pop();
        })
    }));
    let Some(thread) = thread else { return Node::Empty };
    let can_rename = can_patch_thread(&thread, ThreadPatch { name: true, ..Default::default() });
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx="threads.thread-settings-modal.modal-root">
            <Form onSubmit={submit} data-flx="threads.thread-settings-modal.form.submit">
                <modal::Header title={tr!("Thread settings")} data-flx="threads.thread-settings-modal.modal-header" />
                <modal::Content contentClassName={styles::content} data-flx="threads.thread-settings-modal.modal-content">
                    <Input
                        data-flx="threads.thread-settings-modal.input.name"
                        {..form.register(field!(name), Rules::new())}
                        autoComplete="off"
                        disabled={!can_rename}
                        error={form.error("name")}
                        label={tr!("Thread name")}
                        maxLength={THREAD_NAME_MAX_LENGTH}
                        minLength={1}
                        required={true}
                    />
                </modal::Content>
                <modal::Footer data-flx="threads.thread-settings-modal.modal-footer">
                    <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary} data-flx="threads.thread-settings-modal.button.cancel">
                        {tr!(texts::CANCEL)}
                    </Button>
                    <Button type="submit" submitting={form.is_submitting()} data-flx="threads.thread-settings-modal.button.submit">
                        {tr!(texts::SAVE)}
                    </Button>
                </modal::Footer>
            </Form>
        </modal::Root>
    }
}
