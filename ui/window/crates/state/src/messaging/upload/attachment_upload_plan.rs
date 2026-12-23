// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/upload/AttachmentUploadPlan.ts

//! With AttachmentUploadFallbackUtils.ts.

use super::chunked_attachment_uploader::{upload_file_in_chunks, ChunkedUploadPart, ChunkedUploadPlan};
use super::cloud_upload::{cloud_upload, UploadStatus};
use super::local_file::LocalFile;
use crate::app::endpoints;
use crate::messaging::message_request_utils::ApiAttachmentMetadata;
use crate::messaging::send_error::SendError;
use crate::messaging::tasks::{all, spawn};
use crate::runtime_config;
use base::constants::limit_constants::ATTACHMENT_MAX_SIZE_NON_PREMIUM;
use base::{Id, Str};
use host::log::Logger;
use host::http::{self, Abort};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

const LOGGER: Logger = Logger::new("AttachmentUploadPlan");
const MAX_CONCURRENT_FILE_TRANSFERS: usize = 3;
pub const MULTIPART_ATTACHMENT_FALLBACK_MAX_REQUEST_SIZE: f64 = ATTACHMENT_MAX_SIZE_NON_PREMIUM as f64;

pub fn exceeds_multipart_fallback_request_size(files: &[LocalFile]) -> bool {
    files.iter().map(|file| file.size).sum::<f64>() > MULTIPART_ATTACHMENT_FALLBACK_MAX_REQUEST_SIZE
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct PlanPart {
    part_number: u32,
    upload_url: Str,
}

/// How one file gets to the server's storage.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PresignedAttachmentUploadResponseAttachment {
    /// `singlepart` or `multipart`.
    upload_mode: Str,
    id: Value,
    filename: Str,
    upload_filename: Str,
    file_size: f64,
    content_type: Str,
    upload_url: Str,
    upload_id: Str,
    part_size: f64,
    parts: Vec<PlanPart>,
}
use PresignedAttachmentUploadResponseAttachment as Plan;

#[derive(Default, Deserialize)]
#[serde(default)]
struct PresignedAttachmentUploadResponseBody {
    attachments: Vec<Plan>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MultipartAttachmentUpload {
    pub upload_filename: Str,
    pub upload_id: Str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextareaAttachmentUploadResult {
    pub upload_filename: Str,
    pub file_size: f64,
    pub content_type: Str,
}

impl Plan {
    /// `String(entry.id)`
    pub fn id(&self) -> String {
        self.id.as_str().map_or_else(|| self.id.to_string(), String::from)
    }
    fn multipart(&self) -> Option<MultipartAttachmentUpload> {
        let upload = MultipartAttachmentUpload { upload_filename: self.upload_filename.clone(), upload_id: self.upload_id.clone() };
        (self.upload_mode == "multipart").then_some(upload)
    }
    fn check(&self) -> Result<(), Str> {
        if self.upload_mode.is_empty() || self.upload_filename.is_empty() || self.filename.is_empty() {
            return Err("Invalid presigned attachment upload response".into());
        }
        let id = self.id();
        match &*self.upload_mode {
            "singlepart" if self.upload_url.is_empty() => Err(format!("Missing upload_url for singlepart attachment {id}").into()),
            "multipart" if self.upload_id.is_empty() || self.parts.is_empty() => {
                Err(format!("Missing multipart metadata for attachment {id}").into())
            }
            "singlepart" | "multipart" => Ok(()),
            _ => Err(format!("Unknown upload_mode for attachment {id}").into()),
        }
    }
}

pub fn can_use_presigned_attachment_uploads(files: &[LocalFile]) -> bool {
    !files.is_empty()
        && rx::untracked(|| runtime_config().get_snapshot_or_null()).is_some_and(|snapshot| snapshot.features.presigned_attachment_uploads)
}

/// `plan_index_by_id` of the source, with the plans themselves.
pub(crate) fn plans_by_id(plans: Vec<Plan>) -> HashMap<String, Rc<Plan>> {
    plans.into_iter().map(|plan| (plan.id(), Rc::new(plan))).collect()
}

pub async fn request_presigned_attachment_uploads(
    channel_id: Id,
    attachments: &[ApiAttachmentMetadata],
    files: &[LocalFile],
    signal: &Abort,
) -> Result<Vec<Plan>, SendError> {
    let file = |(attachment, file): (&ApiAttachmentMetadata, &LocalFile)| {
        let kind = if file.kind.is_empty() { "application/octet-stream" } else { &*file.kind };
        json!({"id": attachment.id, "filename": attachment.filename, "file_size": file.size, "content_type": kind})
    };
    let body = json!({"attachments": attachments.iter().zip(files).map(file).collect::<Vec<_>>()});
    let request = http::post(endpoints::channel_attachments(channel_id)).json(&body).abort(signal);
    let plans = request.send::<Option<PresignedAttachmentUploadResponseBody>>().await?.unwrap_or_default().attachments;
    plans.iter().try_for_each(Plan::check).map_err(SendError::Other)?;
    Ok(plans)
}

async fn transfer_file_for_plan(file: LocalFile, plan: &Plan, signal: &Abort, on_bytes: impl Fn(f64) + 'static) -> Result<(), SendError> {
    let content_type = plan.content_type.clone();
    let chunked = if plan.multipart().is_some() {
        let part = |part: &PlanPart| ChunkedUploadPart { part_number: part.part_number, upload_url: part.upload_url.clone() };
        ChunkedUploadPlan { file, content_type, part_size: plan.part_size, parts: plan.parts.iter().map(part).collect() }
    } else {
        let parts = vec![ChunkedUploadPart { part_number: 1, upload_url: plan.upload_url.clone() }];
        ChunkedUploadPlan { content_type, part_size: file.size, parts, file }
    };
    upload_file_in_chunks(chunked, signal, on_bytes).await
}

struct Bytes {
    nonce: Id,
    total: f64,
    loaded: RefCell<Vec<f64>>,
    completed: Cell<usize>,
}

impl Bytes {
    fn loaded(&self, index: usize) -> f64 {
        self.loaded.borrow().get(index).copied().unwrap_or_default()
    }
    fn set(&self, index: usize, bytes: f64) {
        if let Some(loaded) = self.loaded.borrow_mut().get_mut(index) {
            *loaded = bytes;
        }
        let (sum, count) = (self.loaded.borrow().iter().sum::<f64>(), self.loaded.borrow().len());
        let part = if self.total > 0.0 { sum / self.total } else { self.completed.get() as f64 / count.max(1) as f64 };
        cloud_upload().update_sending_progress(self.nonce, part * 100.0);
    }
}

fn missing(id: &str) -> SendError {
    SendError::Other(format!("Missing presigned upload metadata for attachment {id}").into())
}

/// Three files at a time. Uploads that have to be completed afterwards are added to `multipart_uploads_to_complete`.
pub(crate) async fn upload_attachments_via_plans(
    nonce: Id,
    attachments: &[ApiAttachmentMetadata],
    files: &[LocalFile],
    plans: &HashMap<String, Rc<Plan>>,
    multipart_uploads_to_complete: &mut Vec<MultipartAttachmentUpload>,
    signal: &Abort,
) -> Result<Vec<ApiAttachmentMetadata>, SendError> {
    let mut transfers = Vec::new();
    for (attachment, file) in attachments.iter().zip(files) {
        let plan = plans.get(&*attachment.id).ok_or_else(|| missing(&attachment.id))?;
        multipart_uploads_to_complete.extend(plan.multipart());
        transfers.push((file, plan));
    }
    let bytes = Rc::new(Bytes {
        nonce,
        total: files.iter().map(|file| file.size).sum(),
        loaded: RefCell::new(vec![0.0; files.len()]),
        completed: Cell::new(0),
    });
    let next = Cell::new(0);
    let run_transfers = || async {
        while let Some((file, plan)) = transfers.get(next.get()) {
            let index = next.replace(next.get() + 1);
            let (told, size) = (bytes.clone(), file.size);
            let on_bytes = move |uploaded: f64| {
                let loaded = uploaded.min(size);
                if loaded > told.loaded(index) {
                    told.set(index, loaded);
                }
            };
            transfer_file_for_plan((*file).clone(), plan, signal, on_bytes).await?;
            bytes.completed.set(bytes.completed.get() + 1);
            bytes.set(index, file.size);
        }
        Ok::<_, SendError>(())
    };
    all((0..MAX_CONCURRENT_FILE_TRANSFERS.min(transfers.len())).map(|_| run_transfers())).await?;
    let finalized = |(attachment, (_, plan)): (&ApiAttachmentMetadata, &(&LocalFile, &Rc<Plan>))| ApiAttachmentMetadata {
        upload_filename: Some(plan.upload_filename.clone()),
        file_size: Some(plan.file_size),
        content_type: Some(plan.content_type.clone()),
        ..attachment.clone()
    };
    Ok(attachments.iter().zip(&transfers).map(finalized).collect())
}

/// While the message is still being written.
pub async fn upload_textarea_attachment_via_plan(
    channel_id: Id,
    attachment_id: u64,
    file: LocalFile,
    plan: &Plan,
    signal: &Abort,
) -> Result<TextareaAttachmentUploadResult, SendError> {
    let size = file.size;
    let report = move |uploaded: f64| {
        let progress = if size <= 0.0 { 0.0 } else { (uploaded.min(size) / size * 100.0).round() };
        cloud_upload().update_attachment(channel_id, attachment_id, |attachment| {
            attachment.status = UploadStatus::Uploading;
            attachment.upload_progress = progress;
        });
    };
    let multipart: Vec<_> = plan.multipart().into_iter().collect();
    if let Err(error) = transfer_file_for_plan(file, plan, signal, report).await {
        abort_multipart_attachment_uploads(channel_id, multipart);
        return Err(error);
    }
    if !multipart.is_empty() {
        complete_multipart_attachment_uploads(channel_id, &multipart, signal).await?;
    }
    Ok(TextareaAttachmentUploadResult {
        upload_filename: plan.upload_filename.clone(),
        file_size: plan.file_size,
        content_type: plan.content_type.clone(),
    })
}

pub async fn complete_multipart_attachment_uploads(
    channel_id: Id,
    uploads: &[MultipartAttachmentUpload],
    signal: &Abort,
) -> Result<(), SendError> {
    let request = http::post(endpoints::channel_attachments_complete(channel_id)).json(&json!({ "uploads": uploads }));
    Ok(request.abort(signal).done().await?)
}

pub fn abort_multipart_attachment_uploads(channel_id: Id, uploads: Vec<MultipartAttachmentUpload>) {
    if uploads.is_empty() {
        return;
    }
    spawn(async move {
        let request = http::post(endpoints::channel_attachments_abort(channel_id)).json(&json!({ "uploads": uploads }));
        if let Err(error) = request.done().await {
            LOGGER.debug(format!("Failed to abort multipart attachment uploads: {error}"));
        }
    });
}
