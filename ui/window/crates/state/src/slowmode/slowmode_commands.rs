// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/slowmode/commands/SlowmodeCommands.ts

use crate::{channel_sticker, slowmode};
use base::constants::limit_constants::CHANNEL_RATE_LIMIT_PER_USER_MAX;
use base::Id;

const MAX_RETRY_AFTER_MS: f64 = CHANNEL_RATE_LIMIT_PER_USER_MAX as f64 * 1000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingMessageSend {
    pub previous_send_timestamp: Option<f64>,
    pub pending_send_timestamp: f64,
}

pub fn prepare_message_send(channel_id: Id) {
    channel_sticker().clear_pending_sticker_on_message_send(channel_id);
}

pub fn record_pending_message_send(channel_id: Id) -> PendingMessageSend {
    let previous_send_timestamp = slowmode().get_last_send_timestamp(channel_id);
    PendingMessageSend { previous_send_timestamp, pending_send_timestamp: slowmode().record_message_send(channel_id) }
}

pub fn confirm_message_send(channel_id: Id, sent_at: f64, pending: Option<PendingMessageSend>) {
    if !sent_at.is_finite() {
        return;
    }
    let anchored = pending.map_or(sent_at, |pending| sent_at.max(pending.pending_send_timestamp));
    slowmode().update_slowmode_timestamp(channel_id, Some(anchored));
}

pub fn discard_pending_message_send(channel_id: Id, pending: PendingMessageSend) {
    if slowmode().get_last_send_timestamp(channel_id) == Some(pending.pending_send_timestamp) {
        slowmode().update_slowmode_timestamp(channel_id, pending.previous_send_timestamp);
    }
}

pub fn update_slowmode_remaining(channel_id: Id, retry_after_ms: f64) {
    slowmode().update_slowmode_remaining(channel_id, retry_after_ms);
}

pub fn clamp_slowmode_retry_after_ms(retry_after_ms: Option<f64>) -> f64 {
    retry_after_ms.filter(|ms| ms.fract() == 0.0 && *ms > 0.0 && *ms <= MAX_RETRY_AFTER_MS).unwrap_or(0.0)
}
