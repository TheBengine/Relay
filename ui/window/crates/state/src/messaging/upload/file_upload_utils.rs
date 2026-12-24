// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/FileUploadUtils.ts

//! With AttachmentUtils.ts.

use super::{cloud_upload, LocalFile};
use crate::messaging::composer_key::ComposerKey;
use crate::app::limit_resolver_adapter::resolve;
use crate::{message_queue, runtime_config};
use base::constants::limit_constants::ATTACHMENT_MAX_SIZE_NON_PREMIUM;
use base::Id;
use host::log::Logger;

const LOGGER: Logger = Logger::new("AttachmentUtils");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileUploadError {
    TooManyAttachments,
    NoFiles,
    EmptyText,
    FileSizeTooLarge { oversized_file_count: usize },
}

fn count_files_above_limit(files: &[LocalFile]) -> usize {
    let max_file_size = rx::untracked(|| resolve("max_attachment_file_size", ATTACHMENT_MAX_SIZE_NON_PREMIUM as f64));
    files.iter().filter(|file| file.size > max_file_size).count()
}

/// The limit is asked for again before a file is refused.
pub async fn count_oversized_attachments(files: &[LocalFile]) -> usize {
    if count_files_above_limit(files) == 0 {
        return 0;
    }
    if let Err(error) = runtime_config().revalidate_discovery().await {
        LOGGER.warn(format!("Failed to refresh the attachment size limit: {error}"));
    }
    count_files_above_limit(files)
}

/// `attachment_key`: whose composer gets them, when it is not the channel's.
pub async fn handle_file_upload(
    channel_id: Id,
    files: Vec<LocalFile>,
    current_attachment_count: usize,
    max_attachments: usize,
    attachment_key: Option<ComposerKey>,
) -> Result<(), FileUploadError> {
    if files.is_empty() {
        return Err(FileUploadError::NoFiles);
    }
    if current_attachment_count + files.len() > max_attachments {
        return Err(FileUploadError::TooManyAttachments);
    }
    let oversized_file_count = count_oversized_attachments(&files).await;
    if oversized_file_count > 0 {
        return Err(FileUploadError::FileSizeTooLarge { oversized_file_count });
    }
    let own = ComposerKey::from(channel_id);
    let key = attachment_key.unwrap_or_else(|| own.clone());
    let attachments = cloud_upload().add_files(&key, files).await;
    if key == own {
        message_queue().start_textarea_attachment_uploads(channel_id, &attachments);
    }
    Ok(())
}

pub async fn convert_text_to_file(
    channel_id: Id,
    text: &str,
    current_attachment_count: usize,
    max_attachments: usize,
    attachment_key: Option<ComposerKey>,
) -> Result<(), FileUploadError> {
    if text.trim().is_empty() {
        return Err(FileUploadError::EmptyText);
    }
    let options = web_sys::FilePropertyBag::new();
    options.set_type("text/plain");
    let parts = js_sys::Array::of1(&text.into());
    let file = web_sys::File::new_with_str_sequence_and_options(&parts, "message.txt", &options).map_err(|_| FileUploadError::NoFiles)?;
    handle_file_upload(channel_id, vec![LocalFile::new(file)], current_attachment_count, max_attachments, attachment_key).await
}
