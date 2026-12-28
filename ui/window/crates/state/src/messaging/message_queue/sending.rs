// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageQueue.tsx

use super::{commands, ids, Completion, MessageQueueStore, SendMessagePayload, Sent, LOGGER};
use crate::app::endpoints;
use crate::messaging::message_request_utils::{build_message_create_request, MessageCreatePayload, MessageCreateRequest};
use crate::messaging::retry_after_utils::resolve_retry_after_ms;
use crate::messaging::send_error::SendError;
use crate::messaging::upload::{cloud_upload, LocalFile};
use crate::slots::{self, MessageSendTooQuick};
use crate::thread_guilds;
use base::Id;
use host::http::{self, Abort};
use host::session::session;
use serde::de::IgnoredAny;
use std::future::Future;

const MESSAGE_SEND_RATE_LIMIT_MAX_AUTOMATIC_RETRIES: u32 = 2;
const MESSAGE_SEND_RATE_LIMIT_MAX_AUTOMATIC_DELAY_MS: f64 = 30.0 * 1000.0;

fn failed(error: SendError) -> Completion {
    Completion::Done(Box::new(Err(error)))
}

fn request_body(payload: &SendMessagePayload) -> MessageCreateRequest {
    build_message_create_request(MessageCreatePayload {
        content: payload.content.clone(),
        nonce: Some(payload.nonce),
        attachments: payload.prepared_attachments.clone(),
        allowed_mentions: payload.allowed_mentions.clone(),
        message_reference: payload.message_reference.clone(),
        flags: payload.flags,
        favorite_meme_id: payload.favorite_meme_id.clone(),
        stickers: payload.stickers.clone(),
        poll: payload.poll.clone(),
        tts: payload.tts,
    })
}

/// Relay keeps this message on the PC while it stands in line here, so it is sent even if Relay closes before its turn.
pub(super) fn keep_in_line(payload: &SendMessagePayload) -> impl Future<Output = ()> + 'static {
    let request = http::post(endpoints::channel_messages(payload.channel_id)).query("relay_in_line", 1).without_blocked_modal();
    let request = request.json(&request_body(payload));
    async move {
        if let Err(error) = request.send::<IgnoredAny>().await {
            LOGGER.warn(format!("A message in line was not kept: {error}"));
        }
    }
}

impl MessageQueueStore {
    pub(super) async fn handle_send(&self, payload: &SendMessagePayload) -> Completion {
        let SendMessagePayload { channel_id, nonce, has_attachments, .. } = *payload;
        if payload.account_key != session().account_key() {
            LOGGER.debug(format!("Discarding a send to channel {channel_id} queued by another account"));
            cloud_upload().remove_message_upload(nonce);
            return failed(SendError::AccountChanged);
        }
        if thread_guilds().is_purged_event(Some(channel_id)) {
            LOGGER.debug(format!("Dropping message send to purged thread {channel_id}"));
            self.discard_purged_thread_send(nonce);
            return failed(SendError::Other("Thread is no longer available".into()));
        }
        let request_body = request_body(payload);
        LOGGER.debug(format!("Sending message to channel {channel_id}"));
        let error = match self.send_message_request(channel_id, nonce, &request_body, &payload.prepared_files).await {
            Ok(message) => {
                LOGGER.debug(format!("Successfully sent message to channel {channel_id}"));
                if has_attachments {
                    if let Some(upload) = rx::untracked(|| cloud_upload().get_message_upload(nonce)) {
                        self.delete_textarea_attachment_uploads(&ids(&upload));
                    }
                    cloud_upload().remove_message_upload(nonce);
                }
                return Completion::Done(Box::new(Ok(message)));
            }
            Err(error) => error,
        };
        LOGGER.error(format!("Failed to send message to channel {channel_id}: {error}"));
        if error.is_rate_limit_error() {
            return self.handle_send_rate_limit(payload, error);
        }
        self.handle_send_error(channel_id, nonce, &error, has_attachments);
        failed(error)
    }

    async fn send_message_request(&self, channel_id: Id, nonce: Id, body: &MessageCreateRequest, files: &[LocalFile]) -> Sent {
        let abort_controller = self.abort_controllers.borrow_mut().entry(nonce).or_insert_with(Abort::new).clone();
        let request = http::post(endpoints::channel_messages(channel_id)).abort(&abort_controller).without_blocked_modal();
        let request = if files.is_empty() {
            Ok(request.json(body))
        } else {
            multipart(body, files).map(|form| {
                request.form(form).on_progress(move |loaded, total| {
                    if let Some(total) = total.filter(|total| *total > 0.0) {
                        cloud_upload().update_sending_progress(nonce, loaded / total * 100.0);
                    }
                })
            })
        };
        let sent = match request {
            Ok(request) => request.send().await.map_err(SendError::Http),
            Err(error) => Err(error),
        };
        self.abort_controllers.borrow_mut().remove(&nonce);
        sent
    }

    fn handle_send_rate_limit(&self, payload: &SendMessagePayload, error: SendError) -> Completion {
        let retry_after_ms = error.http().and_then(resolve_retry_after_ms);
        let retry_count = payload.rate_limit_retry_count.get();
        let automatic = retry_after_ms.filter(|ms| *ms <= MESSAGE_SEND_RATE_LIMIT_MAX_AUTOMATIC_DELAY_MS);
        if let Some(delay) = automatic.filter(|_| retry_count < MESSAGE_SEND_RATE_LIMIT_MAX_AUTOMATIC_RETRIES) {
            payload.rate_limit_retry_count.set(retry_count + 1);
            return Completion::Retry(delay);
        }
        commands::send_error(payload.channel_id, payload.nonce);
        if payload.has_attachments {
            self.restore_failed_message(payload.channel_id, payload.nonce);
        }
        slots::MESSAGE_SEND_TOO_QUICK.call(MessageSendTooQuick { retry_after: retry_after_ms.map(|ms| (ms / 1000.0).ceil()), key: None });
        failed(error)
    }
}

pub(crate) fn multipart(body: &impl serde::Serialize, files: &[LocalFile]) -> Result<web_sys::FormData, SendError> {
    let unwritable = |_| SendError::Other("The message could not be written".into());
    let form = web_sys::FormData::new().map_err(unwritable)?;
    let json = serde_json::to_string(body).map_err(|error| SendError::Other(error.to_string().into()))?;
    form.append_with_str("payload_json", &json).map_err(unwritable)?;
    for (index, file) in files.iter().enumerate() {
        if let Some(blob) = &file.file {
            form.append_with_blob_and_filename(&format!("files[{index}]"), blob, &file.name).map_err(unwritable)?;
        }
    }
    Ok(form)
}
