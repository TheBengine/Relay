// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/MessageCommands.tsx

use super::LOGGER;
use crate::member::guild_members::later::{promise, Resolver};
use crate::messaging::awaited::*;
use crate::messaging::message_queue::{message_queue, PreparedSendAttachments, SendMessagePayload, Sent};
use crate::messaging::message_request_utils::normalize_message_content;
use crate::messaging::tasks::{spawn, Shared};
use crate::messaging_messages;
use crate::slowmode::slowmode_commands;
use base::wire::{self, AllowedMentions, MessageReference, MessageSticker, PollRequest};
use base::{Id, Str};
use host::session::session;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use ui::accessibility::accessibility;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SendMessageParams {
    pub content: Str,
    pub nonce: Id,
    pub has_attachments: bool,
    pub allowed_mentions: Option<AllowedMentions>,
    pub message_reference: Option<MessageReference>,
    pub flags: Option<u32>,
    pub favorite_meme_id: Option<Str>,
    pub stickers: Vec<MessageSticker>,
    pub poll: Option<PollRequest>,
    pub tts: bool,
}

/// Messages with files leave in the order they were sent in, though their files are ready in another
/// (setting `sequential_file_send`).
#[derive(Default)]
struct ChannelSendOrderState {
    next_order: u32,
    next_expected: u32,
    /// None: it is not sent at all.
    pending: BTreeMap<u32, (Option<SendMessagePayload>, Resolver<Option<Sent>>)>,
    processing: bool,
}

thread_local! {
    static CHANNEL_SEND_ORDERS: RefCell<HashMap<Id, ChannelSendOrderState>> = RefCell::default();
}

fn next_channel_order(channel_id: Id) -> u32 {
    CHANNEL_SEND_ORDERS.with_borrow_mut(|all| {
        let state = all.entry(channel_id).or_default();
        state.next_order += 1;
        state.next_order - 1
    })
}

async fn ordered_send_immediately(channel_id: Id, order: u32, payload: Option<SendMessagePayload>) -> Option<Sent> {
    let (resolver, sent) = promise();
    let is_first = CHANNEL_SEND_ORDERS.with_borrow_mut(|all| {
        let state = all.entry(channel_id).or_default();
        state.pending.insert(order, (payload, resolver));
        !std::mem::replace(&mut state.processing, true)
    });
    if is_first {
        spawn(process_sequential_queue(channel_id));
    }
    sent.await
}

async fn process_sequential_queue(channel_id: Id) {
    loop {
        let next = CHANNEL_SEND_ORDERS.with_borrow_mut(|all| {
            let state = all.get_mut(&channel_id)?;
            let entry = state.pending.remove(&state.next_expected);
            if entry.is_some() {
                state.next_expected += 1;
                return entry;
            }
            state.processing = false;
            if state.pending.is_empty() && state.next_expected == state.next_order {
                all.remove(&channel_id);
            }
            None
        });
        let Some((payload, resolver)) = next else { return };
        let sent = match payload {
            Some(payload) => Some(message_queue().send_immediately(&payload).await),
            None => None,
        };
        resolver.resolve(sent);
    }
}

/// Sends a message that already stands in the channel (`create_optimistic`). Begins at once; answers the message as
/// the server took it, or None: then the message is marked as failed and the person has been told.
pub fn send(channel_id: Id, params: SendMessageParams) -> Shared<Option<wire::Message>> {
    let account_key = session().account_key();
    let SendMessageParams { nonce, has_attachments, .. } = params;
    if !message_queue().consume_local_send_reservation(channel_id, nonce) {
        message_queue().reject_local_rate_limited_send(channel_id, nonce, has_attachments);
        return Shared::ready(None);
    }
    let payload = SendMessagePayload {
        account_key,
        channel_id,
        nonce,
        content: params.content,
        has_attachments,
        allowed_mentions: params.allowed_mentions,
        message_reference: params.message_reference,
        flags: params.flags,
        favorite_meme_id: params.favorite_meme_id,
        stickers: params.stickers,
        poll: params.poll,
        tts: params.tts,
        ..Default::default()
    };
    if has_attachments {
        let order = accessibility().sequential_file_send.get_untracked().then(|| next_channel_order(channel_id));
        return Shared::start(async move { received(channel_id, send_with_attachments(payload, order).await?) });
    }
    LOGGER.debug(format!("Enqueueing message for channel {channel_id}"));
    let (resolver, sent) = promise();
    message_queue().enqueue(payload, move |result| resolver.resolve(received(channel_id, result)));
    Shared::start(sent)
}

async fn send_with_attachments(mut payload: SendMessagePayload, order: Option<u32>) -> Option<Sent> {
    let channel_id = payload.channel_id;
    LOGGER.debug(format!("Preparing attachments for channel {channel_id}"));
    let prepared = message_queue().prepare_attachments_for_send(channel_id, payload.nonce, payload.favorite_meme_id.clone()).await;
    let Some(PreparedSendAttachments { attachments, files }) = prepared else {
        if let Some(order) = order {
            ordered_send_immediately(channel_id, order, None).await;
        }
        return None;
    };
    (payload.prepared_attachments, payload.prepared_files) = (attachments, files);
    LOGGER.debug(format!("Sending attachment message immediately for channel {channel_id}"));
    match order {
        Some(order) => ordered_send_immediately(channel_id, order, Some(payload)).await,
        None => Some(message_queue().send_immediately(&payload).await),
    }
}

/// The server's message takes the place of the one with its nonce, also when the live connection brought it before.
fn received(channel_id: Id, sent: Sent) -> Option<wire::Message> {
    match sent {
        Ok(message) => {
            LOGGER.debug(format!("Message sent successfully in channel {channel_id}"));
            messaging_messages().handle_incoming_message(channel_id, &message);
            Some(message)
        }
        Err(error) => {
            LOGGER.debug(format!("Message send failed in channel {channel_id}: {error}"));
            None
        }
    }
}

pub fn reserve_send(channel_id: Id, nonce: Id) -> bool {
    message_queue().reserve_local_send(channel_id, nonce)
}

pub fn local_send_wait_ms(channel_id: Id) -> f64 {
    message_queue().local_send_wait_ms(channel_id)
}

fn sent_at(message: &wire::Message) -> f64 {
    message.timestamp.value().map_or_else(base::time::now, |when| when.0)
}

/// `message_reference`: its type is set here. Whether it reached all of them; the first that fails ends it.
pub async fn forward(channel_ids: &[Id], message_reference: MessageReference, optional_message: Option<&str>) -> bool {
    LOGGER.debug(format!("Forwarding message {:?} to {} channels", message_reference.message_id, channel_ids.len()));
    let comment = optional_message.map(normalize_message_content);
    let flags = comment.as_ref().map_or(0, |comment| comment.flags);
    for &channel_id in channel_ids {
        let params = SendMessageParams {
            nonce: Id::at(base::time::now()),
            message_reference: Some(MessageReference { r#type: wire::Field::Is(1), ..message_reference.clone() }),
            flags: Some(flags),
            ..Default::default()
        };
        let Some(forwarded) = send(channel_id, params).wait().await else {
            LOGGER.warn(format!("Forward send failed in channel {channel_id}"));
            return false;
        };
        slowmode_commands::confirm_message_send(channel_id, sent_at(&forwarded), None);
        let Some(comment) = comment.as_ref().filter(|comment| !comment.content.is_empty()) else { continue };
        let nonce = Id::at(base::time::now() + 1.0);
        let params = SendMessageParams { content: comment.content.clone(), nonce, flags: Some(flags), ..Default::default() };
        let Some(sent) = send(channel_id, params).wait().await else {
            LOGGER.warn(format!("Forward comment send failed in channel {channel_id}"));
            return false;
        };
        slowmode_commands::confirm_message_send(channel_id, sent_at(&sent), None);
    }
    LOGGER.debug("Successfully forwarded message to all channels");
    true
}
