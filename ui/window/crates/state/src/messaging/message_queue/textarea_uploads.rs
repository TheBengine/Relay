// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageQueue.tsx

//! Files that go to the server while their message is still being written.

use super::{message_queue, MessageQueueStore, LOGGER};
use crate::messaging::message_request_utils::ApiAttachmentMetadata;
use crate::messaging::send_error::SendError;
use crate::messaging::tasks::{spawn, Shared};
use crate::messaging::textarea_attachment_upload_cancellation::{plan_textarea_attachment_cancellation, CancellableTextareaAttachmentUpload};
use crate::messaging::upload::attachment_upload_plan::{
    can_use_presigned_attachment_uploads, plans_by_id, request_presigned_attachment_uploads, upload_textarea_attachment_via_plan,
    PresignedAttachmentUploadResponseAttachment, TextareaAttachmentUploadResult,
};
use crate::messaging::upload::cloud_upload::UploadStatus;
use crate::messaging::upload::{cloud_upload, CloudAttachment, LocalFile};
use crate::privacy_preferences;
use base::wire::Field;
use base::Id;
use host::http::Abort;
use host::timers::sleep;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

const TEXTAREA_ATTACHMENT_UPLOAD_CACHE_TTL_MS: f64 = 5.0 * 60.0 * 1000.0;

type Plans = Shared<Result<Rc<HashMap<String, Rc<PresignedAttachmentUploadResponseAttachment>>>, SendError>>;

pub(super) struct TextareaAttachmentUpload {
    pub channel_id: Id,
    started_at: f64,
    request_abort_controller: Abort,
    abort_controller: Abort,
    pub promise: Shared<Result<TextareaAttachmentUploadResult, SendError>>,
    settled: Cell<bool>,
}
impl CancellableTextareaAttachmentUpload for Rc<TextareaAttachmentUpload> {
    fn channel_id(&self) -> Id {
        self.channel_id
    }
    fn request_abort_controller(&self) -> &Abort {
        &self.request_abort_controller
    }
}

pub(super) fn api_attachment(id: String, attachment: &CloudAttachment) -> ApiAttachmentMetadata {
    ApiAttachmentMetadata {
        id: id.into(),
        filename: Some(attachment.filename.clone()),
        title: Field::Is(attachment.filename.clone()),
        description: attachment.description.clone().map_or(Field::Absent, Field::Is),
        flags: Some(attachment.flags),
        duration: attachment.duration.map(f64::ceil),
        waveform: attachment.waveform.clone(),
        ..Default::default()
    }
}

fn show(channel_id: Id, attachment_id: u64, status: UploadStatus, upload_progress: f64) {
    cloud_upload().update_attachment(channel_id, attachment_id, |attachment| {
        attachment.status = status;
        attachment.upload_progress = upload_progress;
    });
}

async fn upload_one(
    channel_id: Id,
    attachment_id: u64,
    file: LocalFile,
    plans: Plans,
    signal: Abort,
) -> Result<TextareaAttachmentUploadResult, SendError> {
    let plans = plans.wait().await?;
    if signal.is_aborted() {
        return Err(SendError::Aborted);
    }
    let missing = || SendError::Other(format!("Missing presigned upload metadata for attachment {attachment_id}").into());
    let plan = plans.get(&attachment_id.to_string()).ok_or_else(missing)?;
    upload_textarea_attachment_via_plan(channel_id, attachment_id, file, plan, &signal).await
}

impl MessageQueueStore {
    pub fn start_textarea_attachment_uploads(&'static self, channel_id: Id, attachments: &[Rc<CloudAttachment>]) {
        if !rx::untracked(|| privacy_preferences().get_preupload_message_attachments()) {
            return;
        }
        let is_new = |attachment: &&Rc<CloudAttachment>| !self.textarea_attachment_uploads.borrow().contains_key(&attachment.id);
        let pending: Vec<_> = attachments.iter().filter(is_new).cloned().collect();
        let files: Vec<LocalFile> = pending.iter().map(|attachment| attachment.file.clone()).collect();
        if !can_use_presigned_attachment_uploads(&files) {
            return;
        }
        self.ensure_textarea_attachment_upload_pruner(channel_id);
        let request_abort_controller = Abort::new();
        let request: Vec<_> = pending.iter().map(|attachment| api_attachment(attachment.id.to_string(), attachment)).collect();
        let signal = request_abort_controller.clone();
        let plans: Plans = Shared::start(async move {
            let plans = request_presigned_attachment_uploads(channel_id, &request, &files, &signal).await;
            if let Err(error) = plans.as_ref().filter_abort() {
                LOGGER.warn(format!("Failed to start background attachment upload; will upload when sending: {error}"));
            }
            plans.map(|plans| Rc::new(plans_by_id(plans)))
        });
        for attachment in pending {
            let id = attachment.id;
            let abort_controller = Abort::new();
            let upload = upload_one(channel_id, id, attachment.file.clone(), plans.clone(), abort_controller.clone());
            let promise = Shared::start(async move {
                let result = upload.await;
                match &result {
                    Ok(_) => show(channel_id, id, UploadStatus::Sending, 100.0),
                    Err(_) => show(channel_id, id, UploadStatus::Pending, 0.0),
                }
                let entry = message_queue().textarea_attachment_uploads.borrow().get(&id).cloned();
                if let Some(entry) = entry {
                    entry.settled.set(true);
                }
                result
            });
            let entry = Rc::new(TextareaAttachmentUpload {
                channel_id,
                started_at: base::time::now(),
                request_abort_controller: request_abort_controller.clone(),
                abort_controller,
                promise,
                settled: Cell::new(false),
            });
            self.textarea_attachment_uploads.borrow_mut().insert(id, entry);
            // Not before: the pruner, told of this change, goes when it finds no upload. (The source does it before.)
            show(channel_id, id, UploadStatus::Uploading, 0.0);
            spawn(async move {
                sleep(TEXTAREA_ATTACHMENT_UPLOAD_CACHE_TTL_MS).await;
                self.forget_old_textarea_attachment_upload(id);
            });
        }
    }

    fn forget_old_textarea_attachment_upload(&self, attachment_id: u64) {
        let is_old = |entry: &&Rc<TextareaAttachmentUpload>| {
            entry.settled.get() && base::time::now() - entry.started_at >= TEXTAREA_ATTACHMENT_UPLOAD_CACHE_TTL_MS
        };
        let old = self.textarea_attachment_uploads.borrow().get(&attachment_id).filter(is_old).cloned();
        if let Some(entry) = old {
            self.textarea_attachment_uploads.borrow_mut().shift_remove(&attachment_id);
            self.dispose_textarea_attachment_upload_pruner_if_idle(entry.channel_id);
        }
    }

    fn ensure_textarea_attachment_upload_pruner(&'static self, channel_id: Id) {
        if self.textarea_attachment_upload_disposers.borrow().contains_key(&channel_id) {
            return;
        }
        let number = cloud_upload().subscribe_to_textarea(channel_id, move || self.cancel_detached_textarea_attachment_uploads(channel_id));
        self.textarea_attachment_upload_disposers.borrow_mut().insert(channel_id, number);
    }

    fn cancel_detached_textarea_attachment_uploads(&self, channel_id: Id) {
        let is_detached = |(id, upload): &(&u64, &Rc<TextareaAttachmentUpload>)| {
            upload.channel_id == channel_id && !cloud_upload().has_attachment(**id)
        };
        let detached: Vec<u64> = self.textarea_attachment_uploads.borrow().iter().filter(is_detached).map(|(id, _)| *id).collect();
        self.cancel_textarea_attachment_uploads(&detached);
        self.dispose_textarea_attachment_upload_pruner_if_idle(channel_id);
    }

    fn dispose_textarea_attachment_upload_pruner_if_idle(&self, channel_id: Id) {
        if self.textarea_attachment_uploads.borrow().values().any(|upload| upload.channel_id == channel_id) {
            return;
        }
        let number = self.textarea_attachment_upload_disposers.borrow_mut().remove(&channel_id);
        if let Some(number) = number {
            cloud_upload().unsubscribe_from_textarea(number);
        }
    }

    pub(super) fn cancel_textarea_attachment_uploads(&self, attachment_ids: &[u64]) {
        let plan = plan_textarea_attachment_cancellation(&self.textarea_attachment_uploads.borrow(), attachment_ids);
        for (id, _) in &plan.cancelled {
            self.textarea_attachment_uploads.borrow_mut().shift_remove(id);
        }
        plan.cancelled.iter().for_each(|(_, upload)| upload.abort_controller.abort());
        plan.request_controllers_to_abort.iter().for_each(Abort::abort);
        plan.channel_ids.into_iter().for_each(|channel_id| self.dispose_textarea_attachment_upload_pruner_if_idle(channel_id));
    }

    pub(super) fn cancel_all_textarea_attachment_uploads(&self) {
        let all: Vec<u64> = self.textarea_attachment_uploads.borrow().keys().copied().collect();
        self.cancel_textarea_attachment_uploads(&all);
    }

    pub(super) fn delete_textarea_attachment_uploads(&self, attachment_ids: &[u64]) {
        let gone: Vec<_> =
            attachment_ids.iter().filter_map(|id| self.textarea_attachment_uploads.borrow_mut().shift_remove(id)).collect();
        gone.iter().for_each(|upload| self.dispose_textarea_attachment_upload_pruner_if_idle(upload.channel_id));
    }
}

trait FilterAbort<'a> {
    fn filter_abort(self) -> Result<(), &'a SendError>;
}
impl<'a, T> FilterAbort<'a> for Result<&'a T, &'a SendError> {
    /// Only an error that was not asked for.
    fn filter_abort(self) -> Result<(), &'a SendError> {
        match self {
            Err(error) if !error.is_abort_error() => Err(error),
            _ => Ok(()),
        }
    }
}
