// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/typing/rolling/RollingTypingSender.ts

use super::rolling_composer_typing_gate::{decide_composer_typing, ComposerTyping};
use base::Id;
use host::http;
use host::log::Logger;
use state::app::endpoints;
use state::typing::rolling_typing_store::TypingOrigin;
use state::typing::typing_send_throttle::{plan_typing_send, TypingSendSlot, TYPING_ROLLING_SKIP_ABOVE_TRACKED};
use state::{rolling_typing, users};
use std::cell::RefCell;
use view::prelude::*;

const LOGGER: Logger = Logger::new("Typing");

struct Slot {
    send: TypingSendSlot,
    _timer: Timer,
}
thread_local! { static SLOT: RefCell<Option<Slot>> = const { RefCell::new(None) }; }

fn slot() -> Option<TypingSendSlot> {
    SLOT.with_borrow(|slot| slot.as_ref().map(|slot| slot.send))
}

pub fn handle_composer_change(channel_id: Id, value: &str, previous_value: Option<&str>, enabled: bool) {
    match decide_composer_typing(previous_value, value, enabled) {
        ComposerTyping::Start => start_typing(channel_id),
        ComposerTyping::Stop => stop_typing(channel_id),
        ComposerTyping::Nothing => {}
    }
}

pub fn start_typing(channel_id: Id) {
    let Some(user_id) = untracked(|| users().current_user_id()) else { return };
    let now = base::time::now();
    let plan = plan_typing_send(slot(), channel_id, user_id, now);
    if plan.drop_slot {
        SLOT.set(None);
    }
    let Some(delay_ms) = plan.delay_ms else { return };
    let send = TypingSendSlot { channel_id, user_id, waiting: true, prev_send: now };
    SLOT.set(Some(Slot { send, _timer: Timer::after(delay_ms, move || fire(send)) }));
    rolling_typing().start(channel_id, user_id, TypingOrigin::Local);
}

pub fn stop_typing(channel_id: Id) {
    let Some(waiting) = slot().filter(|slot| slot.channel_id == channel_id && slot.waiting) else { return };
    SLOT.set(None);
    rolling_typing().remove(channel_id, waiting.user_id);
}

pub fn handle_own_message_sent(channel_id: Id) {
    SLOT.set(None);
    if let Some(user_id) = untracked(|| users().current_user_id()) {
        rolling_typing().remove(channel_id, user_id);
    }
}

fn fire(captured: TypingSendSlot) {
    if slot() != Some(captured) || untracked(|| users().current_user_id()) != Some(captured.user_id) {
        return;
    }
    SLOT.with_borrow_mut(|slot| {
        if let Some(slot) = slot {
            slot.send.waiting = false;
        }
    });
    let channel_id = captured.channel_id;
    if untracked(|| rolling_typing().count_typists(channel_id)) > TYPING_ROLLING_SKIP_ABOVE_TRACKED {
        return;
    }
    view::spawn(async move {
        if let Err(error) = http::post(endpoints::channel_typing(channel_id)).done().await {
            LOGGER.error(format!("Failed to send typing indicator to channel {channel_id}: {error:?}"));
        }
    });
}
