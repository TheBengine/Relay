// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageUploadProgress.tsx

use base::{tr, wire, Id};
use css::MessageUploadProgress as styles;
use icons::{FileIcon, XIcon};
use shared::expressions::upload::format_file_size;
use state::message_queue;
use state::messaging::message_commands;
use state::messaging::upload::cloud_upload::UploadStatus;
use state::messaging::upload::{cloud_upload, MessageUpload};
use state::Message;
use std::rc::Rc;
use ui_base::focus_ring::FocusRing;
use ui_base::theme::rem_from_px;
use view::prelude::*;

const ATTACHMENT_CARD_WIDTH: f64 = 400.0;

/// In percent; `None` while nobody knows.
fn resolve_progress(upload: &MessageUpload) -> Option<f64> {
    if let Some(sending) = upload.sending_progress {
        return Some(sending.round());
    }
    let going = upload.attachments.iter().filter(|file| file.status != UploadStatus::Failed);
    let (count, total) = going.fold((0.0, 0.0), |(count, total), file| (count + 1.0, total + file.upload_progress));
    (count > 0.0).then(|| (total / count).round())
}

/// A file of a message that is on its way.
#[component]
pub fn MessageUploadProgress(message: Rc<Message>, attachment: wire::Attachment) -> Node {
    let nonce = message.nonce.as_deref().and_then(Id::parse);
    let upload = nonce.and_then(|nonce| cloud_upload().get_message_upload(nonce));
    let progress = upload.as_deref().and_then(resolve_progress);
    let failed = upload.iter().flat_map(|upload| upload.attachments.iter()).any(|file| file.status == UploadStatus::Failed);
    let cancel = move || {
        let (Some(nonce), Some(upload)) = (nonce, &upload) else { return };
        message_queue().cancel_request(nonce);
        for file in upload.attachments.iter() {
            cloud_upload().cancel_upload(file.id);
        }
        cloud_upload().remove_message_upload(nonce);
        message_commands::delete_optimistic(message.channel_id, message.id);
    };
    let width = rem_from_px(ATTACHMENT_CARD_WIDTH);
    let bar = match progress {
        None => jsx! {
            <div className={styles::progressBarIndeterminate} data-flx="channel.message-upload-progress.progress-bar-indeterminate" />
        },
        Some(progress) => jsx! {
            <div className={cx![styles::progressBar, if failed { styles::progressBarFailed } else { styles::progressBarNormal }]}
                style={style! { "width" => format!("{progress}%") }} data-flx="channel.message-upload-progress.progress-bar" />
        },
    };
    jsx! {
        <div style={style! { "display" => "grid", "width" => width.clone(), "max-width" => width }} data-flx="channel.message-upload-progress.div">
            <div className={styles::container} data-flx="channel.message-upload-progress.container">
                <div className={styles::iconContainer} data-flx="channel.message-upload-progress.icon-container">
                    <FileIcon size={rem_from_px(32.0)} data-flx="channel.message-upload-progress.file-icon" />
                </div>
                <div className={styles::content} data-flx="channel.message-upload-progress.content">
                    <p className={styles::fileName} data-flx="channel.message-upload-progress.file-name">{attachment.filename.clone()}</p>
                    <p className={styles::fileSize} data-flx="channel.message-upload-progress.file-size">
                        {format_file_size(attachment.size as f64)}
                    </p>
                    <div className={styles::progressContainer} data-flx="channel.message-upload-progress.progress-container">{bar}</div>
                </div>
                <FocusRing offset={-2}>
                    <button type="button" onClick={cancel} className={styles::cancelButton} aria-label={tr!("Cancel upload")}
                        data-flx="channel.message-upload-progress.cancel-button">
                        <XIcon size={rem_from_px(20.0)} weight="bold" data-flx="channel.message-upload-progress.x-icon" />
                    </button>
                </FocusRing>
            </div>
        </div>
    }
}
