// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/typing/rolling/TypingSendThrottle.ts

use base::Id;

pub const TYPING_ROLLING_EXPIRY_MS: i32 = 10000;
const TYPING_ROLLING_SEND_DELAY_MS: i32 = 1500;
const TYPING_ROLLING_THROTTLE_MS: f64 = 8000.0;
const TYPING_ROLLING_IMMEDIATE_SEND_IDLE_MS: f64 = 16000.0;
pub const TYPING_ROLLING_SKIP_ABOVE_TRACKED: usize = 5;
pub const TYPING_ROLLING_MAX_NAMES: usize = 3;
pub const TYPING_ROLLING_OVERFLOW_SLACK_PX: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypingSendSlot {
    pub channel_id: Id,
    pub user_id: Id,
    /// Its timer still runs.
    pub waiting: bool,
    pub prev_send: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypingSendPlan {
    pub drop_slot: bool,
    /// `None`: throttled.
    pub delay_ms: Option<i32>,
}

pub fn plan_typing_send(slot: Option<TypingSendSlot>, channel_id: Id, user_id: Id, now: f64) -> TypingSendPlan {
    let Some(slot) = slot else {
        return TypingSendPlan { drop_slot: false, delay_ms: Some(TYPING_ROLLING_SEND_DELAY_MS) };
    };
    if slot.channel_id != channel_id || slot.user_id != user_id {
        return TypingSendPlan { drop_slot: true, delay_ms: Some(TYPING_ROLLING_SEND_DELAY_MS) };
    }
    if slot.waiting || slot.prev_send + TYPING_ROLLING_THROTTLE_MS > now {
        return TypingSendPlan { drop_slot: false, delay_ms: None };
    }
    let idle_long_enough = slot.prev_send <= now - TYPING_ROLLING_IMMEDIATE_SEND_IDLE_MS;
    TypingSendPlan { drop_slot: false, delay_ms: Some(if idle_long_enough { 0 } else { TYPING_ROLLING_SEND_DELAY_MS }) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_late_first_and_then_at_most_every_eight_seconds() {
        let (channel, user) = (Id(1), Id(2));
        let plan = |slot, now| plan_typing_send(slot, channel, user, now);
        let slot = |waiting, prev_send| Some(TypingSendSlot { channel_id: channel, user_id: user, waiting, prev_send });
        assert_eq!(plan(None, 0.0).delay_ms, Some(1500));
        assert_eq!(plan(slot(true, 0.0), 9000.0).delay_ms, None);
        assert_eq!(plan(slot(false, 0.0), 7999.0).delay_ms, None);
        assert_eq!(plan(slot(false, 0.0), 8000.0).delay_ms, Some(1500));
        assert_eq!(plan(slot(false, 0.0), 16000.0).delay_ms, Some(0));
        let elsewhere = plan_typing_send(slot(true, 0.0), Id(9), user, 10.0);
        assert_eq!(elsewhere, TypingSendPlan { drop_slot: true, delay_ms: Some(1500) });
    }
}
