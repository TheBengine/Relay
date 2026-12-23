// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/alerts/{AttachmentPermissionDeniedModal,FileSizeTooLargeModal,
// TooManyAttachmentsModal,AttachmentUploadConnectivityModal}.tsx

//! The offer to pay for larger files is left out with everything else that is paid for.

use base::constants::limit_constants::ATTACHMENT_MAX_SIZE_NON_PREMIUM;
use base::tr;
use css::Markup;
use markdown::{MarkdownContext, MarkdownOptions, SafeMarkdown};
use shared::expressions::upload::format_file_size;
use state::app::i18n_display_constants::{SUPPORT_EMAIL, SUPPORT_EMAIL_MAILTO};
use state::app::limit_resolver_adapter::resolve;
use state::app::user_limits::get_max_attachments_per_message;
use state::messaging::upload::attachment_upload_plan::MULTIPART_ATTACHMENT_FALLBACK_MAX_REQUEST_SIZE;
use state::runtime_config;
use ui::dialogs::alerts::show_generic_error_modal;
use view::prelude::*;

pub fn show_attachment_permission_denied(has_only_images: bool, can_send_messages: bool) {
    let title = if has_only_images { tr!("Can't paste image here") } else { tr!("Can't upload files here") };
    let description = match (can_send_messages, has_only_images) {
        (false, _) => tr!("You can't send messages in this channel."),
        (_, true) => tr!(
            "Images pasted from your clipboard are sent as attachments, and you don't have permission to attach files in this channel."
        ),
        _ => tr!("You can't attach files in this channel."),
    };
    show_generic_error_modal(Some(title), description);
}

/// `oversized`: how many of the files, if known.
pub fn show_file_size_too_large(oversized: Option<usize>) {
    let limit = rx::untracked(|| resolve("max_attachment_file_size", ATTACHMENT_MAX_SIZE_NON_PREMIUM as f64));
    let size = format_file_size(limit);
    let description = match oversized {
        None => {
            tr!("One or more files you're trying to upload exceed the maximum size limit of {maxSizeFormatted} per file.", maxSizeFormatted = &size)
        }
        Some(2..) => {
            tr!("Some files you're trying to upload exceed the maximum size limit of {maxSizeFormatted} per file.", maxSizeFormatted = &size)
        }
        Some(_) => tr!("The file you're trying to upload exceeds the maximum size limit of {maxSizeFormatted}.", maxSizeFormatted = &size),
    };
    let note = rx::untracked(|| runtime_config().get_snapshot_or_null())
        .and_then(|snapshot| snapshot.app_public.branding.upload_limit_message.clone())
        .filter(|note| !note.is_empty());
    let message = match note {
        None => format!("{description} {}", tr!("This limit is configured by your instance administrator.")).into_node(),
        Some(note) => {
            let options = MarkdownOptions {
                context: MarkdownContext::RestrictedEmbedDescription,
                disable_emoji_info_card: true,
                ..Default::default()
            };
            jsx! { <>
                <span data-flx="messaging.file-size-too-large-modal.description">{description}</span>
                <div className={Markup::markup} data-flx="messaging.file-size-too-large-modal.instance-note">
                    <SafeMarkdown content={note} options={options} />
                </div>
            </> }
        }
    };
    show_generic_error_modal(Some(tr!("File size too large")), message);
}

pub fn show_too_many_attachments() {
    let count = rx::untracked(get_max_attachments_per_message);
    let message = tr!(
        "{count, plural, one {You can only upload # file at a time. Try again with fewer files.} other {You can only upload # files at a time. Try again with fewer files.}}",
        count = count
    );
    show_generic_error_modal(Some(tr!("Whoa, this is heavy")), message);
}

pub fn show_attachment_upload_connectivity() {
    let config = runtime_config();
    let name = rx::untracked(|| config.get_snapshot_or_null()).map(|snapshot| snapshot.app_public.branding.product_name.clone()).unwrap_or_default();
    let size = format_file_size(MULTIPART_ATTACHMENT_FALLBACK_MAX_REQUEST_SIZE);
    let message = if rx::untracked(|| config.is_self_hosted()) {
        tr!(
            "We couldn't connect to the attachment upload service. {PRODUCT_NAME} can fall back to the standard upload path for messages up to {fallbackSizeFormatted} total, but these attachments exceed that combined limit and can't be sent until connectivity is restored. Try again later or contact the administrators of this instance if this keeps happening.",
            PRODUCT_NAME = &name,
            fallbackSizeFormatted = &size
        )
        .into_node()
    } else {
        let before = tr!(
            "We couldn't connect to the attachment upload service. {PRODUCT_NAME} can fall back to the standard upload path for messages up to {fallbackSizeFormatted} total, but these attachments exceed that combined limit and can't be sent until connectivity is restored. Try again later or contact",
            PRODUCT_NAME = &name,
            fallbackSizeFormatted = &size
        );
        jsx! { <>
            {before}" "
            <a href={SUPPORT_EMAIL_MAILTO} target="_blank" rel="noopener noreferrer"
                data-flx="messaging.attachment-upload-connectivity-modal.external-link">{SUPPORT_EMAIL}</a>
            " "{tr!("if this keeps happening.")}
        </> }
    };
    show_generic_error_modal(Some(tr!("Attachment upload unavailable")), message);
}
