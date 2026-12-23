// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/AttachmentPermissionUtils.ts, and what each place that adds files does
// with the answer of `handleFileUpload`

use base::Permissions;
use state::messaging::upload::file_upload_utils::FileUploadError;
use state::{permission, slots, Channel};
use std::rc::Rc;

pub fn can_attach_files_in_channel(channel: &Channel) -> bool {
    channel.is_private() || permission().can(Permissions::ATTACH_FILES, channel)
}

/// Says why when not.
pub fn may_attach_files(channel: &Rc<Channel>) -> bool {
    let may = rx::untracked(|| can_attach_files_in_channel(channel));
    if !may {
        slots::ATTACHMENT_PERMISSION_DENIED.call(channel.clone());
    }
    may
}

pub fn show_upload_error(error: &FileUploadError) {
    match error {
        FileUploadError::TooManyAttachments => slots::TOO_MANY_ATTACHMENTS.call(()),
        FileUploadError::FileSizeTooLarge { .. } => slots::FILE_SIZE_TOO_LARGE.call(()),
        _ => {}
    }
}
