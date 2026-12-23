// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/components/modals/AddGuildStickerModal.tsx

use super::contain_image::{optimize_image, OptimizeError};
use crate::said;
use base::{texts, tr, Id};
use css::AddGuildStickerModal as styles;
use host::http::Error;
use rx::untracked;
use shared::expressions::sticker_form::{StickerFormFields, StickerInputs, StickerPreview, STICKER_FIELDS};
use shared::expressions::upload::format_file_size;
use state::expressions::guild_sticker_commands::{self, StickerCreateRequest};
use state::guilds;
use state::relay::relay_guild_admin::relay_kind;
use ui::commands::modal_commands;
use ui::components::form::{use_form, use_form_submit, Form};
use ui::dialogs::alerts::show_generic_error_modal;
use ui::dialogs::{modal, ConfirmModal, ModalSize};
use ui::field;
use ui::{Button, ButtonVariant};
use view::prelude::*;
use web::{File, Url};

const STICKER_SIDE: u32 = 320;

fn is_size_refusal(error: &Error) -> bool {
    const SIZE_CODES: [&str; 2] = ["BASE64_LENGTH_INVALID", "IMAGE_SIZE_EXCEEDS_LIMIT"];
    let is_about_size = |error: &serde_json::Value| {
        let text = |name: &str| error.get(name).and_then(|text| text.as_str());
        text("path") == Some("image") && text("code").or_else(|| text("message")).is_some_and(|code| SIZE_CODES.contains(&code))
    };
    error.has_code("FILE_SIZE_TOO_LARGE")
        || error.body.as_ref().and_then(|body| body.get("errors")?.as_array()).is_some_and(|errors| errors.iter().any(is_about_size))
}

fn show_size_error(title: Str, message: Str, file_name: Str) {
    modal_commands::push(move || {
        let description = jsx! {
            <div className={styles::errorModalContent} data-flx="expressions.add-guild-sticker-modal.size-error-content">
                <p className={styles::errorModalMessage} data-flx="expressions.add-guild-sticker-modal.size-error-message">{message.clone()}</p>
                <div className={styles::errorModalFileName} data-flx="expressions.add-guild-sticker-modal.size-error-file-name">
                    {tr!("File: {fileName}", fileName = file_name.clone())}
                </div>
            </div>
        };
        jsx! { <ConfirmModal title={title.clone()} description={description} secondaryText={tr!("Back to sticker")} /> }
    });
}

fn show_preparation_error(error: OptimizeError, file_name: Str, max_bytes: f64) {
    let max_size = format_file_size(max_bytes);
    match error {
        OptimizeError::ProcessedTooLarge { bytes } => show_size_error(
            tr!("Sticker couldn't be compressed enough"),
            tr!(
                "We resized and compressed this sticker to 320x320 pixels, but it is still {fileSize}. The limit is {maxSize}. Try a simpler image, fewer colours, or a smaller source file.",
                fileSize = format_file_size(bytes),
                maxSize = max_size
            ),
            file_name,
        ),
        OptimizeError::SourceTooLarge { bytes } => show_size_error(
            tr!("Sticker is too large"),
            tr!(
                "This file is {fileSize}, over the {maxSize} limit. Animated stickers and SVGs must already be small enough to upload. Choose a smaller file or shorten the animation.",
                fileSize = format_file_size(bytes),
                maxSize = max_size
            ),
            file_name,
        ),
        OptimizeError::Failed => show_generic_error_modal(
            Some(tr!("Couldn't create this sticker")),
            tr!("Something went wrong while preparing this sticker. Try another file or try again in a moment."),
        ),
    }
}

#[component]
pub fn AddGuildStickerModal(guild_id: Id, file: File, on_success: Callback) -> Node {
    let is_processing = use_state(|| false);
    let preview_url = use_state(|| None::<Str>);
    let file_name = Str::from(file.name());
    let form = use_form(with!((file_name) move || StickerInputs { name: guild_sticker_commands::sanitize_sticker_name(&file_name).to_string(), ..Default::default() }));
    use_effect((), with!((file) move || {
        let url = Url::create_object_url_with_blob(&file).ok()?;
        preview_url.set(Some(url.clone().into()));
        Some(Cleanup::new(move || {
            let _ = Url::revoke_object_url(&url);
        }))
    }));
    let save = use_form_submit(form, STICKER_FIELDS, "name", with!((file_name) move |values: StickerInputs| {
        let (file, file_name, on_success) = (file.clone(), file_name.clone(), on_success.clone());
        async move {
            let max_bytes = untracked(|| guilds().get_guild(guild_id)).map_or(base::constants::limit_constants::STICKER_MAX_SIZE.into(), |guild| guild.max_sticker_size());
            is_processing.set(true);
            let image = match optimize_image(&file, max_bytes, STICKER_SIDE).await {
                Ok(image) => image,
                Err(error) => {
                    show_preparation_error(error, file_name, max_bytes);
                    is_processing.set(false);
                    return Ok(());
                }
            };
            let sticker = StickerCreateRequest { name: values.name.trim().to_owned().into(), description: values.description.trim().to_owned().into(), tags: values.tags, image };
            match guild_sticker_commands::create(guild_id, &sticker).await {
                Ok(()) => {
                    on_success.run();
                    modal_commands::pop();
                    return Ok(());
                }
                Err(error) => {
                    is_processing.set(false);
                    if !is_size_refusal(&error) {
                        return Err(error);
                    }
                }
            }
            let message = tr!(
                "The upload service rejected this sticker as larger than {maxSize}. Try a smaller file, a simpler image, or a shorter animation.",
                maxSize = format_file_size(max_bytes)
            );
            show_size_error(tr!("Sticker is too large"), message, file_name);
            Ok(())
        }
    }));
    let name = form.watch(field!(name));
    let alt = if name.is_empty() { file_name } else { name.clone().into() };
    let is_processing = is_processing.get();
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="expressions.add-guild-sticker-modal.modal-root">
            <modal::Header title={tr!("Add sticker")} data-flx="expressions.add-guild-sticker-modal.modal-header" />
            <modal::Content data-flx="expressions.add-guild-sticker-modal.modal-content">
                <Form onSubmit={save.clone()} aria-label={tr!("Add sticker form")} data-flx="expressions.add-guild-sticker-modal.form.save">
                    <div className={styles::formContainer} data-flx="expressions.add-guild-sticker-modal.form-container">
                        {preview_url.get().map(|url| jsx! { <StickerPreview imageUrl={url} altText={alt} /> })}
                        <StickerFormFields form={form} disabled={is_processing} nameOnly={relay_kind(guild_id).is_some()} />
                    </div>
                </Form>
            </modal::Content>
            <modal::Footer data-flx="expressions.add-guild-sticker-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={modal_commands::pop} disabled={is_processing}
                    data-flx="expressions.add-guild-sticker-modal.button.pop">{said(texts::CANCEL)}</Button>
                <Button onClick={save} disabled={name.trim().is_empty() || is_processing} submitting={is_processing}
                    data-flx="expressions.add-guild-sticker-modal.button.save">{texts::CREATE}</Button>
            </modal::Footer>
        </modal::Root>
    }
}
