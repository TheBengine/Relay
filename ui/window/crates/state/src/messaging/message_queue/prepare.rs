// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageQueue.tsx

//! With MessageAttachmentUtils.ts.

use super::textarea_uploads::api_attachment;
use super::{ids, MessageQueueStore, LOGGER};
use crate::messaging::message_request_utils::ApiAttachmentMetadata;
use crate::messaging::send_error::SendError;
use crate::messaging::tasks::all;
use crate::messaging::upload::attachment_upload_plan::{
    abort_multipart_attachment_uploads, can_use_presigned_attachment_uploads, complete_multipart_attachment_uploads,
    exceeds_multipart_fallback_request_size, plans_by_id, request_presigned_attachment_uploads, upload_attachments_via_plans, TextareaAttachmentUploadResult,
};
use crate::messaging::upload::{cloud_upload, LocalFile};
use crate::{privacy_preferences, thread_guilds};
use base::{Id, Str};
use host::http::Abort;

/// `files`: those that go with the message itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PreparedSendAttachments {
    pub attachments: Vec<ApiAttachmentMetadata>,
    pub files: Vec<LocalFile>,
}

fn prepare_attachments_for_nonce(nonce: Id, favorite_meme_id: Option<&Str>) -> Result<PreparedSendAttachments, SendError> {
    let upload = rx::untracked(|| cloud_upload().get_message_upload(nonce));
    let upload = upload.ok_or(SendError::Other("No message upload found".into()))?;
    let files = upload.attachments.iter().map(|attachment| attachment.file.clone()).collect();
    let attachments = match favorite_meme_id {
        Some(_) => Vec::new(),
        None => upload.attachments.iter().enumerate().map(|(index, attachment)| api_attachment(index.to_string(), attachment)).collect(),
    };
    Ok(PreparedSendAttachments { attachments, files })
}

impl MessageQueueStore {
    /// None: the message is not sent; the person has been told, or gave it up.
    pub async fn prepare_attachments_for_send(
        &self,
        channel_id: Id,
        nonce: Id,
        favorite_meme_id: Option<Str>,
    ) -> Option<PreparedSendAttachments> {
        if thread_guilds().is_purged_event(Some(channel_id)) {
            self.discard_purged_thread_send(nonce);
            return None;
        }
        let abort_controller = Abort::new();
        self.abort_controllers.borrow_mut().insert(nonce, abort_controller.clone());
        let prepared = self.prepare(channel_id, nonce, favorite_meme_id.as_ref(), &abort_controller).await;
        if abort_controller.is_aborted() && self.abort_controllers.borrow().get(&nonce) == Some(&abort_controller) {
            self.abort_controllers.borrow_mut().remove(&nonce);
        }
        match prepared {
            Ok(prepared) => Some(prepared),
            Err(error) if error.is_abort_error() => None,
            Err(error) => {
                LOGGER.error(format!("Failed to prepare attachments for channel {channel_id}: {error}"));
                self.handle_send_error(channel_id, nonce, &error, true);
                None
            }
        }
    }

    async fn prepare(
        &self,
        channel_id: Id,
        nonce: Id,
        favorite_meme_id: Option<&Str>,
        signal: &Abort,
    ) -> Result<PreparedSendAttachments, SendError> {
        let raw = prepare_attachments_for_nonce(nonce, favorite_meme_id)?;
        if raw.attachments.is_empty() || !can_use_presigned_attachment_uploads(&raw.files) {
            return Ok(raw);
        }
        if let Some(prepared) = self.try_prepare_textarea_attachment_uploads(channel_id, nonce, &raw).await? {
            return Ok(prepared);
        }
        let plans = match request_presigned_attachment_uploads(channel_id, &raw.attachments, &raw.files, signal).await {
            Ok(plans) => plans_by_id(plans),
            Err(error) if error.is_abort_error() || error.is_refused_by_relay() => return Err(error),
            Err(error) if error.is_presigned_upload_endpoint_unreachable() && exceeds_multipart_fallback_request_size(&raw.files) => {
                LOGGER.warn(format!("Presigned attachment upload URL request failed and the files are too large to go with the message: {error}"));
                return Err(SendError::PresignedUploadFallbackUnavailable);
            }
            Err(error) => {
                LOGGER.warn(format!("Presigned attachment upload URL request failed; falling back to multipart message upload: {error}"));
                return Ok(raw);
            }
        };
        if let Some(attachment) = raw.attachments.iter().find(|attachment| !plans.contains_key(&*attachment.id)) {
            return Err(SendError::Other(format!("Missing presigned upload metadata for attachment {}", attachment.id).into()));
        }
        let mut to_complete = Vec::new();
        let attachments = match upload_attachments_via_plans(nonce, &raw.attachments, &raw.files, &plans, &mut to_complete, signal).await {
            Ok(attachments) => attachments,
            Err(error) if error.is_abort_error() => {
                abort_multipart_attachment_uploads(channel_id, to_complete);
                return Err(error);
            }
            Err(error) if error.is_refused_by_relay() => return Err(error),
            Err(error) if exceeds_multipart_fallback_request_size(&raw.files) => {
                LOGGER.warn(format!("Presigned attachment upload failed and the files are too large to go with the message: {error}"));
                return Err(SendError::PresignedUploadFallbackUnavailable);
            }
            Err(error) => {
                LOGGER.warn(format!("Presigned attachment upload failed; falling back to multipart message upload: {error}"));
                cloud_upload().update_sending_progress(nonce, 0.0);
                abort_multipart_attachment_uploads(channel_id, to_complete);
                return Ok(raw);
            }
        };
        if !to_complete.is_empty() {
            complete_multipart_attachment_uploads(channel_id, &to_complete, signal).await?;
        }
        Ok(PreparedSendAttachments { attachments, files: Vec::new() })
    }

    /// None: nothing of it was sent while writing, or not all.
    async fn try_prepare_textarea_attachment_uploads(
        &self,
        channel_id: Id,
        nonce: Id,
        raw: &PreparedSendAttachments,
    ) -> Result<Option<PreparedSendAttachments>, SendError> {
        let Some(message_upload) = rx::untracked(|| cloud_upload().get_message_upload(nonce)) else { return Ok(None) };
        let attachment_ids = ids(&message_upload);
        if attachment_ids.len() != raw.attachments.len() || attachment_ids.len() != raw.files.len() {
            return Ok(None);
        }
        let known = |id: &u64| self.textarea_attachment_uploads.borrow().get(id).filter(|upload| upload.channel_id == channel_id).cloned();
        let uploads: Option<Vec<_>> = attachment_ids.iter().map(known).collect();
        let wanted = rx::untracked(|| privacy_preferences().get_preupload_message_attachments());
        let Some(uploads) = uploads.filter(|_| wanted) else {
            self.cancel_textarea_attachment_uploads(&attachment_ids);
            return Ok(None);
        };
        cloud_upload().start_sending_progress(nonce);
        match all(uploads.iter().map(|upload| upload.promise.wait())).await {
            Ok(results) => {
                cloud_upload().update_sending_progress(nonce, 100.0);
                let finalized = |(attachment, result): (&ApiAttachmentMetadata, _)| {
                    let TextareaAttachmentUploadResult {
                        upload_filename, file_size, content_type
                    } = result;
                    ApiAttachmentMetadata {
                        upload_filename: Some(upload_filename),
                        file_size: Some(file_size),
                        content_type: Some(content_type),
                        ..attachment.clone()
                    }
                };
                let attachments = raw.attachments.iter().zip(results).map(finalized).collect();
                Ok(Some(PreparedSendAttachments { attachments, files: Vec::new() }))
            }
            Err(error) if error.is_abort_error() => Err(error),
            Err(error) => {
                LOGGER.warn(format!("Background attachment upload unavailable; uploading at send time: {error}"));
                self.cancel_textarea_attachment_uploads(&attachment_ids);
                cloud_upload().update_sending_progress(nonce, 0.0);
                Ok(None)
            }
        }
    }

    pub(super) fn discard_purged_thread_send(&self, nonce: Id) {
        if let Some(upload) = rx::untracked(|| cloud_upload().get_message_upload(nonce)) {
            self.cancel_textarea_attachment_uploads(&ids(&upload));
            cloud_upload().remove_message_upload(nonce);
        }
    }
}
