// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageQueue.tsx

//! With lib/list/ListQueue.ts. Prompts to confirm an e-mail address or to claim an account belong to Fluxer's service.

mod errors;
mod prepare;
mod sending;
pub(crate) use sending::multipart;
mod textarea_uploads;

#[cfg(test)]
mod tests;

pub use prepare::PreparedSendAttachments;
use textarea_uploads::TextareaAttachmentUpload;

use crate::messaging::message_commands as commands;
use crate::messaging::message_queue_state_machine::{
    get_message_local_send_wait_ms, resolve_message_local_send_rate_limit_decision, MessageLocalSendRateLimitDecision,
    MessageLocalSendRateLimitInput, MessageLocalSendRateLimitState,
};
use crate::messaging::message_request_utils::ApiAttachmentMetadata;
use crate::messaging::send_error::SendError;
use crate::messaging::tasks::spawn;
use crate::messaging::upload::{cloud_upload, LocalFile};
use crate::slots::{self, MessageSendTooQuick};
use base::wire::{AllowedMentions, Message, MessageReference, MessageSticker, PollRequest};
use base::{Id, Str};
use host::account_work::{self, Phase};
use host::http::Abort;
use host::log::Logger;
use host::timers::sleep;
use indexmap::IndexMap;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

const LOGGER: Logger = Logger::new("MessageQueue");
/// Relay: messages wait in line while their server is away.
const DEFAULT_MAX_SIZE: usize = 50;
const LOCAL_SEND_RATE_LIMIT_MAX_SENDS: u32 = 5;
const LOCAL_SEND_RATE_LIMIT_WINDOW_MS: f64 = 2000.0;
const LOCAL_SEND_RATE_LIMIT_BLOCK_MS: f64 = 3000.0;
const LOCAL_SEND_RATE_LIMIT_TRACKED_CHANNELS_MAX: usize = 128;
const LOCAL_SEND_RESERVATION_TTL_MS: f64 = 30.0 * 1000.0;
const LOCAL_SEND_RESERVATIONS_MAX: usize = 128;
const LOCAL_SEND_RATE_LIMIT_MODAL_KEY_PREFIX: &str = "message-local-send-rate-limit";

#[derive(Default)]
pub struct SendMessagePayload {
    /// Who wrote it (`session().account_key()`).
    pub account_key: Option<Str>,
    pub channel_id: Id,
    pub nonce: Id,
    pub rate_limit_retry_count: Cell<u32>,
    pub content: Str,
    pub has_attachments: bool,
    pub prepared_attachments: Vec<ApiAttachmentMetadata>,
    pub prepared_files: Vec<LocalFile>,
    pub allowed_mentions: Option<AllowedMentions>,
    pub message_reference: Option<MessageReference>,
    pub flags: Option<u32>,
    pub favorite_meme_id: Option<Str>,
    pub stickers: Vec<MessageSticker>,
    pub poll: Option<PollRequest>,
    pub tts: bool,
}

pub type Sent = Result<Message, SendError>;

/// What came of one try.
enum Completion {
    /// Again after so many milliseconds.
    Retry(f64),
    Done(Box<Sent>),
}

struct Entry {
    message: SendMessagePayload,
    success: Box<dyn FnOnce(Sent)>,
}

/// Relay: one line per conversation. A message that waits for its server must not hold back messages to every
/// other conversation.
#[derive(Default)]
struct ConversationQueue {
    queue: RefCell<VecDeque<Entry>>,
    is_draining: Cell<bool>,
}

#[derive(Default)]
pub struct MessageQueueStore {
    abort_controllers: RefCell<HashMap<Id, Abort>>,
    textarea_attachment_uploads: RefCell<IndexMap<u64, Rc<TextareaAttachmentUpload>>>,
    /// Numbers for `unsubscribe_from_textarea`.
    textarea_attachment_upload_disposers: RefCell<HashMap<Id, u64>>,
    /// The one used longest ago comes first.
    local_send_limiters: RefCell<IndexMap<Id, MessageLocalSendRateLimitState>>,
    /// Until when.
    local_send_reservations: RefCell<IndexMap<(Id, Id), f64>>,
    conversations: RefCell<HashMap<Id, Rc<ConversationQueue>>>,
}

fn rate_limit_input(state: MessageLocalSendRateLimitState) -> MessageLocalSendRateLimitInput {
    MessageLocalSendRateLimitInput {
        state,
        now: base::time::now(),
        max_sends: LOCAL_SEND_RATE_LIMIT_MAX_SENDS,
        window_ms: LOCAL_SEND_RATE_LIMIT_WINDOW_MS,
        block_ms: LOCAL_SEND_RATE_LIMIT_BLOCK_MS,
    }
}

impl MessageQueueStore {
    fn handle_account_transition(&self) {
        let controllers = self.abort_controllers.take();
        controllers.values().for_each(Abort::abort);
        self.cancel_all_textarea_attachment_uploads();
        self.local_send_limiters.borrow_mut().clear();
        self.local_send_reservations.borrow_mut().clear();
        cloud_upload().clear_all();
    }

    pub fn is_full(&self, channel_id: Id) -> bool {
        self.conversations.borrow().get(&channel_id).is_some_and(|line| line.queue.borrow().len() >= DEFAULT_MAX_SIZE)
    }

    pub fn enqueue(&'static self, message: SendMessagePayload, success: impl FnOnce(Sent) + 'static) {
        if self.is_full(message.channel_id) {
            let error = SendError::Other(format!("Message queue capacity of {DEFAULT_MAX_SIZE} entries was reached").into());
            LOGGER.error(format!("Rejected message queue entry because capacity was reached: {error}"));
            self.handle_send_error(message.channel_id, message.nonce, &error, message.has_attachments);
            return success(Err(error));
        }
        let line = self.conversations.borrow_mut().entry(message.channel_id).or_default().clone();
        line.queue.borrow_mut().push_back(Entry { message, success: Box::new(success) });
        if line.is_draining.replace(true) {
            return;
        }
        spawn(async move {
            loop {
                let next = line.queue.borrow_mut().pop_front();
                let Some(Entry { message, success }) = next else { break };
                let sent = self.send_immediately(&message).await;
                LOGGER.debug(format!("Finished processing queued item; {} remaining in queue", line.queue.borrow().len()));
                rx::batch(|| success(sent));
                sleep(0.0).await;
            }
            line.is_draining.set(false);
        });
    }

    pub fn reserve_local_send(&self, channel_id: Id, nonce: Id) -> bool {
        let now = base::time::now();
        self.local_send_reservations.borrow_mut().retain(|_, expires_at| *expires_at > now);
        if self.local_send_reservations.borrow().contains_key(&(channel_id, nonce)) {
            return true;
        }
        if !self.consume_local_send_allowance(channel_id) {
            return false;
        }
        let mut reservations = self.local_send_reservations.borrow_mut();
        while reservations.len() >= LOCAL_SEND_RESERVATIONS_MAX {
            reservations.shift_remove_index(0);
        }
        reservations.insert((channel_id, nonce), now + LOCAL_SEND_RESERVATION_TTL_MS);
        true
    }

    pub fn local_send_wait_ms(&self, channel_id: Id) -> f64 {
        let state = self.local_send_limiters.borrow().get(&channel_id).copied();
        state.map_or(0.0, |state| get_message_local_send_wait_ms(rate_limit_input(state)))
    }

    pub fn consume_local_send_reservation(&self, channel_id: Id, nonce: Id) -> bool {
        let expires_at = self.local_send_reservations.borrow_mut().shift_remove(&(channel_id, nonce));
        expires_at.is_some_and(|expires_at| expires_at > base::time::now()) || self.consume_local_send_allowance(channel_id)
    }

    pub fn reject_local_rate_limited_send(&self, channel_id: Id, nonce: Id, has_attachments: bool) {
        commands::send_error(channel_id, nonce);
        if has_attachments {
            self.restore_failed_message(channel_id, nonce);
        }
    }

    fn consume_local_send_allowance(&self, channel_id: Id) -> bool {
        let previous = self.local_send_limiters.borrow_mut().shift_remove(&channel_id).unwrap_or_default();
        let input = rate_limit_input(previous);
        let decision = resolve_message_local_send_rate_limit_decision(input);
        let (next, retry_after_ms) = match decision {
            MessageLocalSendRateLimitDecision::Allow { next } => (next, None),
            MessageLocalSendRateLimitDecision::Block { retry_after_ms, next } => (next, Some(retry_after_ms)),
        };
        {
            let mut limiters = self.local_send_limiters.borrow_mut();
            if limiters.len() >= LOCAL_SEND_RATE_LIMIT_TRACKED_CHANNELS_MAX {
                let runs = |state: &MessageLocalSendRateLimitState| {
                    state.window_started_at.is_some_and(|start| input.now - start < LOCAL_SEND_RATE_LIMIT_WINDOW_MS)
                        || state.blocked_until.is_some_and(|until| input.now < until)
                };
                limiters.retain(|_, state| runs(state));
            }
            while limiters.len() >= LOCAL_SEND_RATE_LIMIT_TRACKED_CHANNELS_MAX {
                limiters.shift_remove_index(0);
            }
            limiters.insert(channel_id, next);
        }
        let Some(retry_after_ms) = retry_after_ms else { return true };
        slots::MESSAGE_SEND_TOO_QUICK.call(MessageSendTooQuick {
            retry_after: Some((retry_after_ms / 1000.0).ceil().max(1.0)),
            key: Some(format!("{LOCAL_SEND_RATE_LIMIT_MODAL_KEY_PREFIX}:{channel_id}").into()),
        });
        false
    }

    pub fn cancel_request(&self, nonce: Id) {
        LOGGER.debug(format!("Cancel message send: {nonce}"));
        if let Some(upload) = rx::untracked(|| cloud_upload().get_message_upload(nonce)) {
            self.cancel_textarea_attachment_uploads(&ids(&upload));
        }
        let controller = self.abort_controllers.borrow_mut().remove(&nonce);
        if let Some(controller) = controller {
            controller.abort();
        }
    }

    /// Past the line of its conversation; what `enqueue` does when its turn has come.
    pub async fn send_immediately(&self, payload: &SendMessagePayload) -> Sent {
        loop {
            match self.handle_send(payload).await {
                Completion::Done(sent) => return *sent,
                Completion::Retry(delay) => {
                    LOGGER.debug(format!("Pausing send retry for {delay}ms due to retry request"));
                    sleep(delay).await;
                }
            }
        }
    }
}

fn ids(upload: &crate::messaging::upload::MessageUpload) -> Vec<u64> {
    upload.attachments.iter().map(|attachment| attachment.id).collect()
}

rx::store!(pub fn message_queue() -> MessageQueueStore = MessageQueueStore::default(););

pub fn start() {
    rx::reaction(
        || crate::privacy_preferences().get_preupload_message_attachments(),
        |enabled, _| {
            if !enabled {
                message_queue().cancel_all_textarea_attachment_uploads();
            }
        },
    )
    .forever();
    std::mem::forget(account_work::on_transition(|phase, _| {
        if phase == Phase::Suspend {
            message_queue().handle_account_transition();
        }
    }));
}
