// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/state/read_states/ReadStateAckQueue.ts

use crate::read_state::read_states_shared::{chunk_entries, in_background, ReadStateAckRequestEntry, ACK_BATCH_DELAY_MS};
use crate::{read_states, users};
use base::Id;
use host::log::Logger;
use host::timers::{now, Timer};
use indexmap::IndexMap;
use std::cell::{Cell, RefCell};

const ACK_BATCH_SIZE: usize = 100;
const ACK_RETRY_BASE_DELAY_MS: f64 = 5000.0;
const ACK_RETRY_MAX_DELAY_MS: f64 = 60000.0;

const LOGGER: Logger = Logger::new("ReadStates");

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingAck {
    pub channel_id: Id,
    pub message_id: Id,
    pub deadline: f64,
    pub attempt: i32,
    pub user_id: Option<Id>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum FlushMode {
    Due,
    All,
}

/// What was read here and the server is not told yet. It belongs to [`read_states`].
#[derive(Default)]
pub struct ReadStateAckQueue {
    pending_acks: RefCell<IndexMap<Id, PendingAck>>,
    ack_flush_timer: RefCell<Option<Timer>>,
    is_flushing_acks: Cell<bool>,
}

fn current_user_id() -> Option<Id> {
    users().get_current_user().map(|user| user.id)
}

fn clear_in_flight(channel_id: Id, message_id: Option<Id>) {
    if let Some(state) = read_states().get_if_exists(channel_id) {
        if message_id.is_none() || state.in_flight_ack_message_id.get() == message_id {
            state.in_flight_ack_message_id.set(None);
        }
    }
}

impl ReadStateAckQueue {
    pub fn clear(&self) {
        self.pending_acks.take();
        self.clear_ack_flush_timer();
    }

    pub fn capture(&self) -> Vec<PendingAck> {
        self.pending_acks.borrow().values().copied().collect()
    }

    fn get(&self, channel_id: Id) -> Option<PendingAck> {
        self.pending_acks.borrow().get(&channel_id).copied()
    }

    pub fn restore(&'static self, preserved: &[PendingAck]) {
        let current_user_id = current_user_id();
        for pending in preserved {
            let Some(state) = read_states().get_if_exists(pending.channel_id) else { continue };
            if pending.user_id != current_user_id || Some(pending.message_id) <= state.ack_message_id() {
                continue;
            }
            self.pending_acks.borrow_mut().insert(pending.channel_id, PendingAck { deadline: now(), ..*pending });
        }
        if self.pending_acks.borrow().is_empty() {
            return;
        }
        self.schedule_ack_flush();
        in_background(self.flush(FlushMode::All));
    }

    pub fn enqueue(&'static self, channel_id: Id, message_id: Id, immediate: bool, had_mentions: bool) {
        if read_states().is_preview_channel(channel_id) {
            return;
        }
        let deadline = now() + if immediate || had_mentions { 0.0 } else { ACK_BATCH_DELAY_MS };
        let user_id = current_user_id();
        let existing = self.get(channel_id).filter(|found| found.user_id == user_id);
        let pending = PendingAck {
            channel_id,
            message_id: existing.map_or(message_id, |existing| existing.message_id.max(message_id)),
            deadline: existing.map_or(deadline, |existing| existing.deadline.min(deadline)),
            attempt: existing.map_or(0, |existing| existing.attempt),
            user_id,
        };
        self.pending_acks.borrow_mut().insert(channel_id, pending);
        if let Some(state) = read_states().get_if_exists(channel_id) {
            state.in_flight_ack_message_id.set(Some(pending.message_id));
        }
        self.schedule_ack_flush();
    }

    fn clear_ack_flush_timer(&self) {
        self.ack_flush_timer.take();
    }

    fn schedule_ack_flush(&'static self) {
        self.clear_ack_flush_timer();
        let next = self.pending_acks.borrow().values().map(|pending| pending.deadline).reduce(f64::min);
        let Some(next) = next.filter(|_| !self.is_flushing_acks.get()) else { return };
        let timer = Timer::after((next - now()).max(0.0), move || {
            self.ack_flush_timer.take();
            in_background(self.flush(FlushMode::Due));
        });
        self.ack_flush_timer.replace(Some(timer));
    }

    pub fn cancel(&'static self, channel_id: Id) {
        let deleted = self.pending_acks.borrow_mut().shift_remove(&channel_id).is_some();
        clear_in_flight(channel_id, None);
        if deleted {
            self.schedule_ack_flush();
        }
    }

    pub fn cancel_if_covered(&'static self, channel_id: Id, acked_message_id: Id) {
        if self.get(channel_id).is_some_and(|pending| acked_message_id >= pending.message_id) {
            self.cancel(channel_id);
        }
    }

    pub async fn flush(&'static self, mode: FlushMode) {
        if self.is_flushing_acks.get() {
            return;
        }
        self.clear_ack_flush_timer();
        self.drop_other_account_acks();
        let now = now();
        let mut due = self.capture();
        due.retain(|pending| mode == FlushMode::All || pending.deadline <= now);
        if due.is_empty() {
            self.schedule_ack_flush();
            return;
        }
        self.is_flushing_acks.set(true);
        for mut chunk in chunk_entries(&due, ACK_BATCH_SIZE) {
            let current_user_id = self.drop_other_account_acks();
            chunk.retain(|entry| entry.user_id == current_user_id);
            if !chunk.is_empty() {
                self.send_ack_chunk(&chunk).await;
            }
        }
        self.is_flushing_acks.set(false);
        self.schedule_ack_flush();
    }

    fn drop_other_account_acks(&self) -> Option<Id> {
        let current_user_id = current_user_id();
        for pending in self.capture() {
            if pending.user_id != current_user_id {
                self.pending_acks.borrow_mut().shift_remove(&pending.channel_id);
                clear_in_flight(pending.channel_id, Some(pending.message_id));
            }
        }
        current_user_id
    }

    async fn send_ack_chunk(&'static self, entries: &[PendingAck]) {
        let request = |entry: &PendingAck| ReadStateAckRequestEntry {
            channel_id: entry.channel_id,
            message_id: entry.message_id,
            mention_count: None,
            manual: None,
        };
        let is_current = |entry: &PendingAck| self.get(entry.channel_id).is_some_and(|now| now.message_id == entry.message_id);
        match read_states().post_ack_entries(&entries.iter().map(request).collect::<Vec<_>>()).await {
            Ok(response) => {
                read_states().apply_ack_response(&response, false);
                for entry in entries.iter().filter(|entry| is_current(entry)) {
                    self.pending_acks.borrow_mut().shift_remove(&entry.channel_id);
                    clear_in_flight(entry.channel_id, Some(entry.message_id));
                }
            }
            Err(error) => {
                LOGGER.error(format!("Failed to flush read-state acknowledgements: {error:?}"));
                let now = now();
                for entry in entries.iter().filter(|entry| is_current(entry)) {
                    if let Some(current) = self.pending_acks.borrow_mut().get_mut(&entry.channel_id) {
                        current.attempt += 1;
                        let delay = ACK_RETRY_BASE_DELAY_MS * 2f64.powi(current.attempt - 1);
                        current.deadline = now + delay.min(ACK_RETRY_MAX_DELAY_MS);
                    }
                }
            }
        }
    }
}
