// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/EditAltTextModal.tsx
// and components/alerts/AltTextUpdateFailedModal.tsx

use base::constants::api_error_codes::api_error_codes;
use base::constants::limit_constants::MAX_ATTACHMENT_ALT_TEXT_LENGTH;
use base::{tr, Id, Permissions, Str};
use css::AttachmentEditModal as styles;
use host::http::{self, Error};
use host::log::Logger;
use serde_json::{json, Value};
use state::app::endpoints;
use state::permissions::permission::On;
use state::{permission, users, Message};
use std::rc::Rc;
use ui::commands::{modal_commands, toast_commands};
use ui::components::form::{use_form, Form, Rules, Textarea};
use ui::dialogs::alerts::GenericErrorModal;
use ui::dialogs::{modal, ModalSize};
use ui::hooks::use_cursor_at_end;
use ui::{field, Button, ButtonVariant, Trans};
use view::prelude::*;

static LOG: Logger = Logger::new("EditAltTextModal");

#[derive(Clone, PartialEq)]
struct FormInputs {
    description: String,
}

/// Whether the person may say what a picture or video of this message shows.
pub fn can_edit_alt_text(message: &Message, attachment_id: Option<Id>, snapshot_index: Option<usize>) -> bool {
    if snapshot_index.is_some() || message.message_snapshots.is_some() {
        return false;
    }
    let attachment = message.attachments.iter().find(|attachment| Some(attachment.id) == attachment_id);
    let kind = attachment.and_then(|attachment| attachment.content_type.cloned()).unwrap_or_default().to_lowercase();
    if !kind.starts_with("image/") && !kind.starts_with("video/") {
        return false;
    }
    let is_own = users().current_user().is_some_and(|user| user.id == message.author.id);
    is_own || permission().can(Permissions::MANAGE_MESSAGES, On::Channel(message.channel_id))
}

fn show_failure(error: &Error) {
    let message = if error.has_code(api_error_codes::UNKNOWN_MESSAGE) {
        tr!("This message no longer exists.")
    } else if error.has_code(api_error_codes::MISSING_PERMISSIONS) {
        tr!("You can't edit this message.")
    } else if error.has_code(api_error_codes::FEATURE_TEMPORARILY_DISABLED) {
        tr!("Editing is temporarily unavailable. Please try again later.")
    } else {
        tr!("Couldn't update the alt text. Please try again.")
    };
    modal_commands::push(modal_commands::modal(move || {
        jsx! { <GenericErrorModal title={tr!("Couldn't update alt text")} message={&message} /> }
    }));
}

async fn save(message: Rc<Message>, attachment_id: Id, description: String) {
    let description = Some(description).filter(|text| !text.is_empty());
    let file = |id: Id| {
        if id == attachment_id { json!({"id": id, "description": description}) } else { json!({"id": id}) }
    };
    let attachments: Vec<Value> = message.attachments.iter().map(|attachment| file(attachment.id)).collect();
    let body = json!({"content": message.content, "attachments": attachments});
    match http::patch(endpoints::channel_message(message.channel_id, message.id)).json(&body).send::<Value>().await {
        Ok(_) => {
            toast_commands::success(tr!("Alt text updated"));
            modal_commands::pop();
        }
        Err(error) => {
            LOG.error(format!("Failed to update alt text: {error}"));
            show_failure(&error);
        }
    }
}

#[component]
pub fn EditAltTextModal(message: Rc<Message>, attachment_id: Id) -> Node {
    let form = use_form(|| {
        let attachment = message.attachments.iter().find(|attachment| attachment.id == attachment_id);
        let description: Option<Str> = attachment.and_then(|attachment| attachment.description.cloned());
        FormInputs { description: description.unwrap_or_default().to_string() }
    });
    let is_submitting = use_state(|| false);
    let textarea_ref = use_cursor_at_end();
    let description = form.watch(field!(description));
    let can_submit = !is_submitting.get() && description.encode_utf16().count() <= MAX_ATTACHMENT_ALT_TEXT_LENGTH as usize;
    let submit = form.submit(move |data: FormInputs| {
        let saving = save(message.clone(), attachment_id, data.description);
        Box::pin(async move {
            if can_submit {
                is_submitting.set(true);
                saving.await;
                is_submitting.set(false);
            }
        })
    });
    let on_key_down = |e: KeyboardEvent| {
        if e.key() == "Enter" && (e.ctrl_key() || e.meta_key()) {
            e.prevent_default();
            e.stop_propagation();
            let form = e.target().and_then(|target| target.dyn_into::<web::Element>().ok()?.closest("form").ok()?);
            if let Some(form) = form.and_then(|form| form.dyn_into::<web::HtmlFormElement>().ok()) {
                let _ = form.request_submit();
            }
        }
    };
    let close = Callback::<()>::new(|()| modal_commands::pop());
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx="messaging.edit-alt-text-modal.modal-root">
            <Form on_submit={submit} aria-label={tr!("Edit alt text form")} data-flx="messaging.edit-alt-text-modal.form.submit">
                <modal::Header title={tr!("Edit alt text")} on_close={close} data-flx="messaging.edit-alt-text-modal.modal-header" />
                <modal::Content content_class_name={styles::content} data-flx="messaging.edit-alt-text-modal.content">
                    <Textarea data-flx="messaging.edit-alt-text-modal.textarea"
                        {..form.register(field!(description), Rules::new())}
                        ref={textarea_ref} autoFocus={true} onKeyDown={on_key_down}
                        value={Str::from(description)} label={tr!("Alt text description")}
                        placeholder={tr!("Describe this media for screen readers")} min_rows={3.0} max_rows={8.0}
                        show_character_count={true} max_length={MAX_ATTACHMENT_ALT_TEXT_LENGTH} disabled={is_submitting.get()} />
                </modal::Content>
                <modal::Footer data-flx="messaging.edit-alt-text-modal.modal-footer">
                    <Button onClick={|| modal_commands::pop()} variant={ButtonVariant::Secondary} disabled={is_submitting.get()}
                        data-flx="messaging.edit-alt-text-modal.button.cancel"><Trans>{tr!("Cancel")}</Trans></Button>
                    <Button type="submit" disabled={!can_submit} data-flx="messaging.edit-alt-text-modal.button.submit"><Trans>{tr!("Save")}</Trans></Button>
                </modal::Footer>
            </Form>
        </modal::Root>
    }
}
