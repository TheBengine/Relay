// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/GuildEmojiTab.tsx (handleFileSelect) and
// emoji/components/modals/EmojiUploadModal.tsx

use super::contain_image::{can_use_file, optimize_image, OptimizeError};
use crate::said;
use base::{tr, Id};
use css::{EmojiUploadModal as modal_styles, GuildEmojiTab as styles};
use host::http::Error;
use shared::expressions::upload::{format_file_size, unsupported_file_type};
use state::expressions::guild_emoji_commands::{self, EmojiUploadFailure, EmojiUploadRequest};
use ui::commands::modal_commands;
use ui::components::spinner::Spinner;
use ui::dialogs::alerts::show_generic_error_modal;
use ui::dialogs::{modal, ConfirmModal, ModalSize};
use view::prelude::*;
use web::File;

const MAX_EMOJIS_PER_UPLOAD: usize = 50;
const EMOJI_SIDE: u32 = 128;

#[component]
fn EmojiUploadModal(count: usize) -> Node {
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="emoji.emoji-upload-modal.modal-root">
            <modal::Header title={said(tr!("Uploading emojis"))} hideCloseButton data-flx="emoji.emoji-upload-modal.modal-header" />
            <modal::Content data-flx="emoji.emoji-upload-modal.modal-content">
                <modal::ContentLayout className={modal_styles::container} data-flx="emoji.emoji-upload-modal.container">
                    <Spinner data-flx="emoji.emoji-upload-modal.spinner" />
                    <p className={modal_styles::message} data-flx="emoji.emoji-upload-modal.message">
                        {tr!("{count, plural, one {Uploading # emoji. This may take a little while.} other {Uploading # emojis. This may take a little while.}}", count)}
                    </p>
                </modal::ContentLayout>
            </modal::Content>
        </modal::Root>
    }
}

fn show_failures(title: Str, intro: Node, failures: Vec<EmojiUploadFailure>) {
    modal_commands::push(move || {
        let items: Vec<Node> = failures.iter().enumerate().map(|(index, failed)| jsx! {
            <div key={format!("{}-{index}", failed.name)} className={styles::modalErrorItem} data-flx="guild.guild-tabs.guild-emoji-tab.emoji-failures.item">
                <div className={styles::modalErrorDetails} data-flx="guild.guild-tabs.guild-emoji-tab.emoji-failures.details">
                    <div className={styles::modalErrorName} data-flx="guild.guild-tabs.guild-emoji-tab.emoji-failures.name">{&failed.name}</div>
                    <div className={styles::modalErrorMessage} data-flx="guild.guild-tabs.guild-emoji-tab.emoji-failures.message">{&failed.error}</div>
                </div>
            </div>
        }).collect();
        let description = jsx! {
            <div className={styles::modalErrorContainer} data-flx="guild.guild-tabs.guild-emoji-tab.emoji-failures">
                <p className={styles::modalErrorIntro} data-flx="guild.guild-tabs.guild-emoji-tab.emoji-failures.intro">{intro.clone()}</p>
                {items}
            </div>
        };
        jsx! { <ConfirmModal title={title.clone()} description={description} /> }
    });
}

fn show_none_prepared(failures: Vec<EmojiUploadFailure>) {
    let intro = said(tr!("Unable to prepare any emojis for upload. The following errors occurred:"));
    show_failures(tr!("Failed to prepare emojis"), intro, failures);
}

fn preparation_error(error: OptimizeError, max_size: &str) -> Str {
    let max_size = max_size.to_owned();
    match error {
        OptimizeError::ProcessedTooLarge { bytes } => tr!(
            "We resized and compressed this emoji to 128x128 pixels, but it is still {fileSize}. The limit is {maxSize}. Try a simpler image, fewer colours, or a smaller source file.",
            fileSize = format_file_size(bytes),
            maxSize = max_size
        ),
        OptimizeError::SourceTooLarge { bytes } => tr!(
            "This file is {fileSize}, over the {maxSize} limit. Animated emojis and SVGs must already be small enough to upload. Choose a smaller file or shorten the animation.",
            fileSize = format_file_size(bytes),
            maxSize = max_size
        ),
        OptimizeError::Failed => tr!("This emoji could not be prepared. Try another file or try again in a moment."),
    }
}

fn upload_error(error: &Error, start: usize) -> EmojiUploadFailure {
    let fields: Vec<String> = error.field_errors().iter().map(|(_, message)| message.to_string()).collect();
    let told = if fields.is_empty() { error.message.clone() } else { Some(fields.join(", ").into()) };
    let message = told.unwrap_or_else(|| tr!("Failed to upload emojis. Try again."));
    let label = Str::from(format!("#{}", start + 1));
    EmojiUploadFailure {
        name: label.clone(),
        error: tr!("Failed to upload emojis starting at {startLabel}: {errorMsg}", startLabel = label, errorMsg = message),
    }
}

/// Makes the files fit and sends them. `uploaded` runs, while the window that says so is still open, when some came through.
pub async fn upload_emojis(guild_id: Id, files: Vec<File>, available_slots: f64, max_bytes: f64, uploaded: impl AsyncFnOnce()) {
    let (mut usable, mut failures) = (Vec::new(), Vec::new());
    for file in files {
        if can_use_file(&file).await {
            usable.push(file);
        } else {
            failures.push(EmojiUploadFailure { name: file.name().into(), error: unsupported_file_type() });
        }
    }
    if available_slots <= 0.0 {
        show_generic_error_modal(
            Some(tr!("No emoji slots available")),
            tr!("You can't add more emojis. Delete some existing emojis to make room."),
        );
        return;
    }
    if available_slots.is_finite() {
        usable.truncate(available_slots as usize);
    }
    if usable.is_empty() {
        return show_none_prepared(failures);
    }
    let count = usable.len();
    modal_commands::push(move || jsx! { <EmojiUploadModal count={count} /> });
    let max_size = format_file_size(max_bytes);
    let (mut prepared, mut unprepared) = (Vec::new(), Vec::new());
    for file in usable {
        match optimize_image(&file, max_bytes, EMOJI_SIDE).await {
            Ok(image) => prepared.push(EmojiUploadRequest { name: guild_emoji_commands::sanitize_emoji_name(&file.name()), image }),
            Err(error) => unprepared.push(EmojiUploadFailure { name: file.name().into(), error: preparation_error(error, &max_size) }),
        }
    }
    if prepared.is_empty() {
        modal_commands::pop_by_type::<EmojiUploadModal>();
        return show_none_prepared(unprepared);
    }
    failures.append(&mut unprepared);
    let (mut has_error, mut has_uploaded) = (false, false);
    for (index, chunk) in prepared.chunks(MAX_EMOJIS_PER_UPLOAD).enumerate() {
        match guild_emoji_commands::bulk_upload(guild_id, chunk, None).await {
            Ok(result) => {
                has_uploaded |= !result.success.is_empty();
                has_error |= !result.failed.is_empty();
                failures.extend(result.failed);
            }
            Err(error) => {
                has_error = true;
                failures.push(upload_error(&error, index * MAX_EMOJIS_PER_UPLOAD));
            }
        }
    }
    if !has_error || has_uploaded {
        uploaded().await;
    }
    modal_commands::pop_by_type::<EmojiUploadModal>();
    if !failures.is_empty() {
        let intro = tr!("Review these files and try again with smaller or simpler images.").into_node();
        show_failures(tr!("Some emojis couldn't be added"), intro, failures);
    }
}
