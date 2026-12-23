// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/MessageCommands.tsx

use super::dialogs::{show_crosspost_failure, show_delete_failure_modal, show_edit_failure_modal, show_published_edit_limit_modal};
use super::LOGGER;
use crate::app::endpoints;
use crate::messaging::awaited::*;
use crate::messaging::message_request_utils::{build_message_edit_request, ApiMessageEditAttachmentMetadata, MessageEditPayload};
use crate::messaging::tasks::Shared;
use crate::messaging_messages;
use crate::slots::{self, Toast};
use crate::user::account_limit_utils::{block_if_account_limited, handle_account_limited_error};
use base::constants::channel_constants::message_flags;
use base::wire::{self, AllowedMentions};
use base::{tr, Id, Str};
use host::http::{self, Error};
use serde::Deserialize;
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;

const MESSAGE_EDIT_MAX_RETRIES: u32 = 5;
const MESSAGE_EDIT_TIMEOUT_MS: u32 = 30_000;

thread_local! {
    static PENDING_DELETE_PROMISES: RefCell<HashMap<Id, Shared<Result<(), Error>>>> = RefCell::default();
}

/// None: it failed, and the person has been told.
pub async fn edit(
    channel_id: Id,
    message_id: Id,
    content: Option<Str>,
    flags: Option<u32>,
    allowed_mentions: Option<AllowedMentions>,
    attachments: Option<Vec<ApiMessageEditAttachmentMetadata>>,
) -> Option<wire::Message> {
    LOGGER.debug(format!("Editing message {message_id} in channel {channel_id}"));
    let message = rx::untracked(|| messaging_messages().get_message(channel_id, message_id));
    let is_published = message.is_some_and(|message| message.is_crossposted());
    let request = http::patch(endpoints::channel_message(channel_id, message_id))
        .json(&build_message_edit_request(MessageEditPayload { content, attachments, allowed_mentions, flags }))
        .retries(MESSAGE_EDIT_MAX_RETRIES)
        .timeout(MESSAGE_EDIT_TIMEOUT_MS)
        .without_blocked_modal();
    // An edit of a published message counts against a small number of edits.
    let request = if is_published { request } else { request.auto_retry() };
    match request.send::<Option<wire::Message>>().await {
        Ok(message) => {
            LOGGER.debug(format!("Message edited successfully: {message_id} in channel {channel_id}"));
            message
        }
        Err(error) => {
            LOGGER.error(format!("Message edit failed: {message_id} in channel {channel_id}: {error}"));
            show_edit_failure_modal(&error);
            None
        }
    }
}

/// Begins at once; what is answered need not be waited for. When it fails the person has been told.
pub fn remove(channel_id: Id, message_id: Id) -> Shared<Result<(), Error>> {
    if let Some(pending) = PENDING_DELETE_PROMISES.with_borrow(|all| all.get(&message_id).cloned()) {
        LOGGER.debug(format!("Using in-flight delete request for message {message_id}"));
        return pending;
    }
    let promise = Shared::start(async move {
        LOGGER.debug(format!("Deleting message {message_id} in channel {channel_id}"));
        let result = http::delete(endpoints::channel_message(channel_id, message_id)).done().await;
        PENDING_DELETE_PROMISES.with_borrow_mut(|all| all.remove(&message_id));
        match &result {
            Ok(()) => LOGGER.debug(format!("Successfully deleted message {message_id} in channel {channel_id}")),
            Err(error) => {
                LOGGER.error(format!("Failed to delete message {message_id} in channel {channel_id}: {error}"));
                show_delete_failure_modal(error, message_id);
            }
        }
        result
    });
    PENDING_DELETE_PROMISES.with_borrow_mut(|all| all.insert(message_id, promise.clone()));
    promise
}

/// Publishes a message of an announcement channel to the channels that follow it.
pub async fn crosspost(channel_id: Id, message_id: Id) -> bool {
    LOGGER.debug(format!("Publishing message {message_id} in channel {channel_id}"));
    if block_if_account_limited() {
        return false;
    }
    match http::post(endpoints::channel_message_crosspost(channel_id, message_id)).without_blocked_modal().done().await {
        Ok(()) => {
            slots::TOAST.call(Toast { kind: "success", text: tr!("Message published") });
            true
        }
        Err(error) => {
            LOGGER.error(format!("Failed to publish message {message_id} in channel {channel_id}: {error}"));
            show_crosspost_failure(&error);
            false
        }
    }
}

pub async fn toggle_suppress_embeds(channel_id: Id, message_id: Id, current_flags: u32) -> Result<(), Error> {
    let is_suppressed = current_flags & message_flags::SUPPRESS_EMBEDS == message_flags::SUPPRESS_EMBEDS;
    let doing = if is_suppressed { "unsuppress" } else { "suppress" };
    let flags = current_flags ^ message_flags::SUPPRESS_EMBEDS;
    match http::patch(endpoints::channel_message(channel_id, message_id)).json(&json!({ "flags": flags })).done().await {
        Ok(()) => LOGGER.debug(format!("Successfully {doing}ed embeds for message {message_id}")),
        Err(error) => {
            LOGGER.error(format!("Failed to toggle suppress embeds: {error}"));
            if !handle_account_limited_error(&error) && !show_published_edit_limit_modal(&error) {
                return Err(error);
            }
        }
    }
    Ok(())
}

/// How many there were.
pub async fn purge_personal_notes(channel_id: Id) -> Result<u32, Error> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Answer {
        deleted_count: u32,
    }
    LOGGER.debug(format!("Purging personal notes channel {channel_id}"));
    let answer = http::post(endpoints::channel_messages_purge(channel_id)).json(&json!({})).send::<Answer>().await;
    let answer = answer.inspect_err(|error| LOGGER.error(format!("Failed to purge personal notes channel {channel_id}: {error}")))?;
    LOGGER.debug(format!("Purged {} messages from personal notes {channel_id}", answer.deleted_count));
    Ok(answer.deleted_count)
}

/// False: the limit for edits of published messages; the person has been told.
pub async fn delete_attachment(channel_id: Id, message_id: Id, attachment_id: Id) -> Result<bool, Error> {
    LOGGER.debug(format!("Deleting attachment {attachment_id} from message {message_id}"));
    match http::delete(endpoints::channel_message_attachment(channel_id, message_id, attachment_id)).done().await {
        Ok(()) => Ok(true),
        Err(error) => {
            LOGGER.error(format!("Failed to delete attachment: {error}"));
            if show_published_edit_limit_modal(&error) { Ok(false) } else { Err(error) }
        }
    }
}
