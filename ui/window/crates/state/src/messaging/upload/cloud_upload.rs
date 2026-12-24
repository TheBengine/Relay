// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/upload/CloudUpload.ts

//! The taskbar's progress (`DesktopUploadProgressBridge`) is Fluxer's desktop app only.

mod probe;

use super::local_attachment_preview_utils::{should_eagerly_preview_local_image, should_eagerly_preview_local_video};
use super::local_file::LocalFile;
use crate::messaging::composer_key::ComposerKey;
use crate::messaging::tasks::all;
use base::constants::channel_constants::message_attachment_flags;
use base::wire::{AllowedMentions, MessageReference};
use base::{Id, Str};
use host::log::Logger;
use rx::ObsMap;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::convert::Infallible;
use std::rc::Rc;

const LOGGER: Logger = Logger::new("CloudUpload");
const MESSAGE_UPLOAD_TTL_MS: f64 = 5.0 * 60.0 * 1000.0;
const CLEANUP_INTERVAL_MS: f64 = 60.0 * 1000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UploadStatus {
    #[default]
    Pending,
    Uploading,
    Failed,
    Sending,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UploadStage {
    #[default]
    Idle,
    Queued,
    Uploading,
    Processing,
    Completed,
    Failed,
    Canceled,
}

/// A file in a composer or in a message on its way.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CloudAttachment {
    pub id: u64,
    pub channel_id: ComposerKey,
    pub file: LocalFile,
    pub filename: Str,
    pub description: Option<Str>,
    pub flags: u32,
    pub preview_url: Option<Str>,
    pub thumbnail_url: Option<Str>,
    pub width: f64,
    pub height: f64,
    pub status: UploadStatus,
    /// Whole percent.
    pub upload_progress: f64,
    pub spoiler: bool,
    /// Seconds.
    pub duration: Option<f64>,
    pub waveform: Option<Str>,
    pub is_voice_message: bool,
}
type Attachments = Rc<[Rc<CloudAttachment>]>;

/// What goes back into the composer when the message does not arrive.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MessageUploadMetadata {
    pub content: Option<Str>,
    pub message_reference: Option<MessageReference>,
    pub allowed_mentions: Option<AllowedMentions>,
    pub flags: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MessageUpload {
    pub nonce: Id,
    pub channel_id: ComposerKey,
    pub attachments: Attachments,
    pub metadata: MessageUploadMetadata,
    pub sending_progress: Option<f64>,
    pub stage: UploadStage,
}

type Listener = Rc<dyn Fn()>;

#[derive(Default)]
pub struct CloudUploadManager {
    last_attachment_id: Cell<u64>,
    textarea_attachments: ObsMap<ComposerKey, Attachments>,
    message_uploads: ObsMap<Id, Rc<MessageUpload>>,
    message_upload_timestamps: RefCell<HashMap<Id, f64>>,
    attachment_index: RefCell<HashMap<u64, Rc<CloudAttachment>>>,
    textarea_listeners: RefCell<Vec<(u64, ComposerKey, Listener)>>,
    last_listener: Cell<u64>,
}

fn revoke(attachment: &CloudAttachment) {
    for url in [&attachment.preview_url, &attachment.thumbnail_url].into_iter().flatten() {
        let _ = web_sys::Url::revoke_object_url(url);
    }
}

fn replaced(attachments: &Attachments, id: u64, change: impl FnOnce(&mut CloudAttachment)) -> Option<(Attachments, Rc<CloudAttachment>)> {
    let mut attachments = attachments.to_vec();
    let place = attachments.iter_mut().find(|attachment| attachment.id == id)?;
    change(Rc::make_mut(place));
    let changed = place.clone();
    Some((attachments.into(), changed))
}

fn without(attachments: &Attachments, id: u64) -> Attachments {
    attachments.iter().filter(|attachment| attachment.id != id).cloned().collect()
}

impl CloudUploadManager {
    fn set_textarea(&self, channel_id: &ComposerKey, attachments: Attachments) {
        self.textarea_attachments.insert(channel_id.clone(), attachments);
        let listeners: Vec<Listener> =
            self.textarea_listeners.borrow().iter().filter(|(_, key, _)| key == channel_id).map(|(_, _, listener)| listener.clone()).collect();
        listeners.iter().for_each(|listener| listener());
    }

    fn textarea(&self, channel_id: &ComposerKey) -> Attachments {
        rx::untracked(|| self.textarea_attachments.get(channel_id)).unwrap_or_default()
    }

    fn upload(&self, nonce: Id) -> Option<Rc<MessageUpload>> {
        rx::untracked(|| self.message_uploads.get(&nonce))
    }

    fn set_message_upload(&self, nonce: Id, upload: Option<MessageUpload>) {
        match upload {
            Some(upload) => {
                self.message_upload_timestamps.borrow_mut().insert(nonce, base::time::now());
                self.message_uploads.insert(nonce, Rc::new(upload));
            }
            None => {
                self.message_upload_timestamps.borrow_mut().remove(&nonce);
                self.message_uploads.remove(&nonce);
            }
        }
    }

    fn index(&self, attachments: &[Rc<CloudAttachment>]) {
        self.attachment_index.borrow_mut().extend(attachments.iter().map(|attachment| (attachment.id, attachment.clone())));
    }

    fn cleanup_stale_uploads(&self) {
        let now = base::time::now();
        let is_stale = |at: &f64| now - at > MESSAGE_UPLOAD_TTL_MS;
        let stale: Vec<Id> = self.message_upload_timestamps.borrow().iter().filter(|(_, at)| is_stale(at)).map(|(nonce, _)| *nonce).collect();
        for nonce in stale {
            LOGGER.debug(format!("Cleaning up stale upload for nonce {nonce}"));
            self.remove_message_upload(nonce);
        }
    }

    /// Followed while drawing; also `attachments$` and `useTextareaAttachments`.
    pub fn get_textarea_attachments(&self, channel_id: impl Into<ComposerKey>) -> Attachments {
        self.textarea_attachments.get(&channel_id.into()).unwrap_or_default()
    }

    pub fn has_attachment(&self, attachment_id: u64) -> bool {
        self.attachment_index.borrow().contains_key(&attachment_id)
    }

    /// Calls `listener` now and after every change, at once. Answers a number for `unsubscribe_from_textarea`.
    pub fn subscribe_to_textarea(&self, channel_id: impl Into<ComposerKey>, listener: impl Fn() + 'static) -> u64 {
        let number = self.last_listener.get() + 1;
        self.last_listener.set(number);
        let listener: Listener = Rc::new(listener);
        self.textarea_listeners.borrow_mut().push((number, channel_id.into(), listener.clone()));
        listener();
        number
    }

    pub fn unsubscribe_from_textarea(&self, number: u64) {
        let mut all = self.textarea_listeners.borrow_mut();
        let gone = all.iter().position(|(known, ..)| *known == number).map(|at| all.remove(at));
        drop(all);
        drop(gone);
    }

    /// Followed while drawing; also `messageUpload$` and `useMessageUpload`.
    pub fn get_message_upload(&self, nonce: Id) -> Option<Rc<MessageUpload>> {
        self.message_uploads.get(&nonce)
    }

    pub async fn add_files(&self, channel_id: impl Into<ComposerKey>, files: Vec<LocalFile>) -> Vec<Rc<CloudAttachment>> {
        if files.is_empty() {
            return Vec::new();
        }
        let channel_id = channel_id.into();
        let new = self.create_attachments(&channel_id, files).await;
        self.index(&new);
        let existing = self.textarea(&channel_id);
        self.set_textarea(&channel_id, existing.iter().chain(&new).cloned().collect());
        new
    }

    /// Files that do not go through the composer.
    pub async fn create_and_start_uploads(&self, channel_id: impl Into<ComposerKey>, files: Vec<LocalFile>) -> Vec<Rc<CloudAttachment>> {
        let attachments = self.create_attachments(&channel_id.into(), files).await;
        self.index(&attachments);
        attachments
    }

    pub fn remove_attachment(&self, channel_id: impl Into<ComposerKey>, attachment_id: u64) {
        let channel_id = channel_id.into();
        let attachments = self.textarea(&channel_id);
        if let Some(attachment) = attachments.iter().find(|attachment| attachment.id == attachment_id) {
            self.attachment_index.borrow_mut().remove(&attachment_id);
            revoke(attachment);
        }
        self.set_textarea(&channel_id, without(&attachments, attachment_id));
    }

    /// `patch` of the source is what `change` does.
    pub fn update_attachment(&self, channel_id: impl Into<ComposerKey>, attachment_id: u64, change: impl FnOnce(&mut CloudAttachment)) {
        let channel_id = channel_id.into();
        let has = |attachments: &Attachments| attachments.iter().any(|attachment| attachment.id == attachment_id);
        let attachments = self.textarea(&channel_id);
        if has(&attachments) {
            if let Some((next, updated)) = replaced(&attachments, attachment_id, change) {
                self.index(&[updated]);
                self.set_textarea(&channel_id, next);
            }
            return;
        }
        let uploads = rx::untracked(|| self.message_uploads.values());
        let Some(upload) = uploads.into_iter().find(|upload| upload.channel_id == channel_id && has(&upload.attachments)) else { return };
        if let Some((attachments, updated)) = replaced(&upload.attachments, attachment_id, change) {
            self.index(&[updated]);
            self.set_message_upload(upload.nonce, Some(MessageUpload { attachments, ..(*upload).clone() }));
        }
    }

    pub fn clear_textarea(&self, channel_id: impl Into<ComposerKey>, preserve_blobs: bool) {
        let channel_id = channel_id.into();
        for attachment in self.textarea(&channel_id).iter() {
            self.attachment_index.borrow_mut().remove(&attachment.id);
            if !preserve_blobs {
                revoke(attachment);
            }
        }
        self.set_textarea(&channel_id, Attachments::default());
    }

    pub fn clear_all(&self) {
        let (channels, nonces) = rx::untracked(|| (self.textarea_attachments.keys(), self.message_uploads.keys()));
        channels.iter().for_each(|channel_id| self.clear_textarea(channel_id, false));
        nonces.into_iter().for_each(|nonce| self.remove_message_upload(nonce));
    }

    pub fn reorder_attachments(&self, channel_id: impl Into<ComposerKey>, new_order: &[Rc<CloudAttachment>]) {
        self.index(new_order);
        self.set_textarea(&channel_id.into(), new_order.into());
    }

    /// Takes the composer's files, or the given ones, into the message `nonce`.
    pub fn claim_attachments_for_message(
        &self,
        channel_id: impl Into<ComposerKey>,
        nonce: Id,
        attachments: Option<&[Rc<CloudAttachment>]>,
        metadata: MessageUploadMetadata,
    ) -> Attachments {
        let channel_id = channel_id.into();
        let claimed: Attachments = attachments.map_or_else(|| self.textarea(&channel_id), Into::into);
        if claimed.is_empty() {
            return claimed;
        }
        let upload = MessageUpload {
            nonce,
            channel_id: channel_id.clone(),
            attachments: claimed.clone(),
            metadata,
            sending_progress: None,
            stage: UploadStage::Queued,
        };
        rx::batch(|| {
            self.set_message_upload(nonce, Some(upload));
            self.index(&claimed);
            if attachments.is_none() {
                self.set_textarea(&channel_id, Attachments::default());
            }
        });
        claimed
    }

    pub fn remove_message_upload(&self, nonce: Id) {
        for attachment in self.upload(nonce).iter().flat_map(|upload| upload.attachments.iter()) {
            self.attachment_index.borrow_mut().remove(&attachment.id);
            revoke(attachment);
        }
        self.set_message_upload(nonce, None);
    }

    pub fn restore_attachments_to_textarea(&self, nonce: Id) {
        let Some(upload) = self.upload(nonce) else { return };
        rx::batch(|| {
            self.index(&upload.attachments);
            self.set_textarea(&upload.channel_id, upload.attachments.clone());
            self.set_message_upload(nonce, None);
        });
    }

    /// Shares the progress of the whole message out over its files, one after the other.
    pub fn update_sending_progress(&self, nonce: Id, progress_percent: f64) {
        let Some(upload) = self.upload(nonce) else { return };
        let clamped = if progress_percent.is_finite() { progress_percent.clamp(0.0, 100.0) } else { 0.0 };
        let normalized = clamped / 100.0;
        let total: f64 = upload.attachments.iter().map(|attachment| attachment.file.size).sum();
        let total = if total > 0.0 { total } else { upload.attachments.len() as f64 };
        let mut end = 0.0;
        let share = |attachment: &Rc<CloudAttachment>| {
            let (start, ratio) = (end, attachment.file.size / total);
            end += ratio;
            let local = match normalized {
                _ if normalized <= start => 0.0,
                _ if normalized >= end => 1.0,
                _ => (normalized - start) / ratio,
            };
            let upload_progress = (local * 100.0).round();
            let status = match attachment.status {
                UploadStatus::Pending | UploadStatus::Uploading if upload_progress == 100.0 => UploadStatus::Sending,
                UploadStatus::Pending if upload_progress > 0.0 => UploadStatus::Uploading,
                status => status,
            };
            Rc::new(CloudAttachment { status, upload_progress, ..(**attachment).clone() })
        };
        let attachments = upload.attachments.iter().map(share).collect();
        let stage = if normalized >= 1.0 { UploadStage::Completed } else { UploadStage::Uploading };
        self.set_message_upload(nonce, Some(MessageUpload { stage, sending_progress: Some(clamped), attachments, ..(*upload).clone() }));
    }

    pub fn start_sending_progress(&self, nonce: Id) {
        let Some(upload) = self.upload(nonce) else { return };
        let begin = |attachment: &Rc<CloudAttachment>| match attachment.status {
            UploadStatus::Pending => Rc::new(CloudAttachment { status: UploadStatus::Uploading, ..(**attachment).clone() }),
            _ => attachment.clone(),
        };
        let attachments = upload.attachments.iter().map(begin).collect();
        self.set_message_upload(nonce, Some(MessageUpload { stage: UploadStage::Uploading, attachments, ..(*upload).clone() }));
    }

    pub fn cancel_upload(&self, attachment_id: u64) {
        let Some(attachment) = self.attachment_index.borrow_mut().remove(&attachment_id) else {
            LOGGER.warn(format!("Cannot cancel upload: attachment {attachment_id} not found"));
            return;
        };
        revoke(&attachment);
        let uploads = rx::untracked(|| self.message_uploads.values());
        if let Some(upload) = uploads.into_iter().find(|upload| upload.attachments.iter().any(|known| known.id == attachment_id)) {
            let attachments = without(&upload.attachments, attachment_id);
            self.set_message_upload(upload.nonce, Some(MessageUpload { attachments, ..(*upload).clone() }));
        }
        if rx::untracked(|| self.textarea_attachments.contains(&attachment.channel_id)) {
            self.set_textarea(&attachment.channel_id, without(&self.textarea(&attachment.channel_id), attachment_id));
        }
        LOGGER.debug(format!("Cancelled upload for attachment {attachment_id}"));
    }

    async fn create_attachments(&self, channel_id: &ComposerKey, files: Vec<LocalFile>) -> Vec<Rc<CloudAttachment>> {
        let created = all(files.into_iter().map(|file| async move { Ok::<_, Infallible>(self.create_attachment(channel_id, file).await) }));
        created.await.unwrap_or_default()
    }

    async fn create_attachment(&self, channel_id: &ComposerKey, file: LocalFile) -> Rc<CloudAttachment> {
        let spoiler = file.name.starts_with("SPOILER_");
        let blob = file.file.as_ref();
        let preview_url = blob.filter(|_| should_eagerly_preview_local_image(&file));
        let preview_url: Option<Str> = preview_url.and_then(|file| web_sys::Url::create_object_url_with_blob(file).ok()).map(Into::into);
        let media = match (&preview_url, blob) {
            (Some(url), _) => probe::get_image_dimensions(url).await,
            (None, Some(blob)) if should_eagerly_preview_local_video(&file) => probe::get_video_data(blob).await,
            _ => Ok(probe::Media::default()),
        };
        let media = media.unwrap_or_else(|error| {
            LOGGER.warn(format!("Error getting file data of {}: {error}", file.name));
            Default::default()
        });
        let id = self.last_attachment_id.get() + 1;
        self.last_attachment_id.set(id);
        Rc::new(CloudAttachment {
            id,
            channel_id: channel_id.clone(),
            filename: file.name.clone(),
            file,
            flags: if spoiler { message_attachment_flags::IS_SPOILER } else { 0 },
            preview_url,
            thumbnail_url: media.thumbnail_url,
            width: media.width,
            height: media.height,
            spoiler,
            ..Default::default()
        })
    }
}

rx::store!(pub fn cloud_upload() -> CloudUploadManager = CloudUploadManager::default(););

pub fn start() {
    std::mem::forget(host::timers::Timer::every(CLEANUP_INTERVAL_MS, || cloud_upload().cleanup_stale_uploads()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messaging::tasks::{settle, spawn};

    fn add(channel: ComposerKey, sizes: &[f64]) -> Vec<Rc<CloudAttachment>> {
        let files = sizes.iter().map(|size| LocalFile { name: "a.bin".into(), size: *size, ..Default::default() }).collect();
        let added = Rc::new(RefCell::new(Vec::new()));
        let out = added.clone();
        spawn(async move { *out.borrow_mut() = cloud_upload().add_files(channel, files).await });
        settle();
        added.take()
    }

    #[test]
    fn files_go_from_the_composer_to_the_message_and_back() {
        let channel = ComposerKey::from(Id(1));
        let added = add(channel.clone(), &[100.0, 300.0]);
        let told = Rc::new(Cell::new(0));
        let count = told.clone();
        let number = cloud_upload().subscribe_to_textarea(&channel, move || count.set(count.get() + 1));
        cloud_upload().claim_attachments_for_message(&channel, Id(9), None, MessageUploadMetadata::default());
        assert!(cloud_upload().get_textarea_attachments(&channel).is_empty() && cloud_upload().has_attachment(added[0].id));

        let shown = || {
            let upload = cloud_upload().get_message_upload(Id(9)).unwrap();
            (upload.stage, upload.attachments.iter().map(|one| (one.upload_progress, one.status)).collect::<Vec<_>>())
        };
        use UploadStatus::*;
        cloud_upload().update_sending_progress(Id(9), 10.0);
        assert_eq!(shown(), (UploadStage::Uploading, vec![(40.0, Uploading), (0.0, Pending)]));
        cloud_upload().update_sending_progress(Id(9), 62.5);
        assert_eq!(shown(), (UploadStage::Uploading, vec![(100.0, Sending), (50.0, Uploading)]));
        cloud_upload().update_sending_progress(Id(9), f64::NAN);
        assert_eq!(shown().1, [(0.0, Sending), (0.0, Uploading)]);

        cloud_upload().update_attachment(&channel, added[1].id, |one| one.description = Some("d".into()));
        cloud_upload().restore_attachments_to_textarea(Id(9));
        assert_eq!(cloud_upload().get_message_upload(Id(9)), None);
        assert_eq!(cloud_upload().get_textarea_attachments(&channel)[1].description.as_deref(), Some("d"));
        cloud_upload().cancel_upload(added[0].id);
        assert_eq!(cloud_upload().get_textarea_attachments(&channel).len(), 1);
        assert_eq!(told.get(), 4);
        cloud_upload().unsubscribe_from_textarea(number);
        cloud_upload().clear_all();
        assert_eq!((told.get(), cloud_upload().has_attachment(added[1].id)), (4, false));
    }
}
