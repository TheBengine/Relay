// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/AttachmentEditModal.tsx

use base::constants::channel_constants::message_attachment_flags::IS_SPOILER;
use base::constants::limit_constants::MAX_ATTACHMENT_ALT_TEXT_LENGTH;
use base::tr;
use css::AttachmentEditModal as styles;
use state::messaging::composer_key::ComposerKey;
use state::messaging::upload::{cloud_upload, CloudAttachment};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::components::form::{use_form, Form, Input, Rules, SetValue, Switch, Textarea};
use ui::dialogs::{modal, ModalSize};
use ui::field;
use ui::hooks::use_cursor_at_end;
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

#[derive(Clone, PartialEq)]
struct FormInputs {
    filename: String,
    spoiler: bool,
    description: String,
}

#[component]
pub fn AttachmentEditModal(composer_key: ComposerKey, attachment: Rc<CloudAttachment>) -> Node {
    let form = use_form(|| FormInputs {
        filename: attachment.filename.to_string(),
        spoiler: attachment.flags & IS_SPOILER != 0,
        description: attachment.description.as_deref().unwrap_or_default().to_owned(),
    });
    let filename_ref = use_cursor_at_end();
    let kind = attachment.file.kind.to_lowercase();
    let is_alt_text_supported = kind.starts_with("image/") || kind.starts_with("video/");
    let id = attachment.id;
    let submit = form.submit(move |data: FormInputs| {
        cloud_upload().update_attachment(&composer_key, id, |file| {
            file.filename = data.filename.into();
            file.flags = if data.spoiler { file.flags | IS_SPOILER } else { file.flags & !IS_SPOILER };
            file.spoiler = data.spoiler;
            if is_alt_text_supported {
                file.description = Some(data.description.trim()).filter(|text| !text.is_empty()).map(|text| text.to_owned().into());
            }
        });
        modal_commands::pop();
        Box::pin(async {})
    });
    let close = Callback::<()>::new(|()| modal_commands::pop());
    let description = form.watch(field!(description));
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx="messaging.attachment-edit-modal.modal-root">
            <Form on_submit={submit} data-flx="messaging.attachment-edit-modal.form.submit">
                <modal::Header title={tr!("Edit attachment")} on_close={close} data-flx="messaging.attachment-edit-modal.modal-header" />
                <modal::Content content_class_name={styles::content} data-flx="messaging.attachment-edit-modal.modal-content">
                    <Input data-flx="messaging.attachment-edit-modal.input.text" {..form.register(field!(filename), Rules::new())}
                        ref={filename_ref} autoFocus={true} label={tr!("Filename")} minLength={1} maxLength={512} required={true}
                        type="text" spellCheck={false} />
                    {is_alt_text_supported.then(|| jsx! {
                        <Textarea data-flx="messaging.attachment-edit-modal.textarea"
                            {..form.register(field!(description), Rules::new())}
                            value={Str::from(description)} label={tr!("Alt text description")}
                            placeholder={tr!("Describe this media for screen readers")} min_rows={3.0} max_rows={8.0}
                            show_character_count={true} max_length={MAX_ATTACHMENT_ALT_TEXT_LENGTH} />
                    })}
                    <Switch label={tr!("Mark as spoiler")} value={form.watch(field!(spoiler))}
                        on_change={move |value: bool| form.set_value(field!(spoiler), value, SetValue::default())}
                        data-flx="messaging.attachment-edit-modal.switch.set-value" />
                </modal::Content>
                <modal::Footer data-flx="messaging.attachment-edit-modal.modal-footer">
                    <Button onClick={|| modal_commands::pop()} variant={ButtonVariant::Secondary}
                        data-flx="messaging.attachment-edit-modal.button.pop"><Trans>{tr!("Cancel")}</Trans></Button>
                    <Button type="submit" data-flx="messaging.attachment-edit-modal.button.submit"><Trans>{tr!("Save")}</Trans></Button>
                </modal::Footer>
            </Form>
        </modal::Root>
    }
}
