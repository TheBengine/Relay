// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageQueueStateMachine.ts

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageQueueSendExecutionDecision {
    SimulateFailure,
    RequestNetwork,
}

pub fn resolve_message_queue_send_execution_decision(force_failure: bool) -> MessageQueueSendExecutionDecision {
    if force_failure {
        MessageQueueSendExecutionDecision::SimulateFailure
    } else {
        MessageQueueSendExecutionDecision::RequestNetwork
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MessageLocalSendRateLimitState {
    pub window_started_at: Option<f64>,
    pub sent_count: u32,
    pub blocked_until: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
pub struct MessageLocalSendRateLimitInput {
    pub state: MessageLocalSendRateLimitState,
    pub now: f64,
    pub max_sends: u32,
    pub window_ms: f64,
    pub block_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MessageLocalSendRateLimitDecision {
    Allow { next: MessageLocalSendRateLimitState },
    Block { retry_after_ms: f64, next: MessageLocalSendRateLimitState },
}

impl MessageLocalSendRateLimitInput {
    /// How long a block that was made before still holds.
    fn timed_block(&self) -> Option<f64> {
        self.state.blocked_until.map(|until| until - self.now).filter(|left| *left > 0.0)
    }
    fn is_window_expired(&self) -> bool {
        self.state.window_started_at.is_none_or(|start| self.now - start >= self.window_ms)
    }
    fn should_block_new_attempt(&self) -> bool {
        self.max_sends == 0 || !self.is_window_expired() && self.state.sent_count >= self.max_sends
    }
}

pub fn get_message_local_send_wait_ms(input: MessageLocalSendRateLimitInput) -> f64 {
    if let Some(left) = input.timed_block() {
        return left;
    }
    if !input.should_block_new_attempt() {
        return 0.0;
    }
    (input.state.window_started_at.unwrap_or(input.now) + input.window_ms - input.now).max(0.0)
}

pub fn resolve_message_local_send_rate_limit_decision(input: MessageLocalSendRateLimitInput) -> MessageLocalSendRateLimitDecision {
    use MessageLocalSendRateLimitDecision::*;
    let State { window_started_at, sent_count, .. } = input.state;
    if let Some(retry_after_ms) = input.timed_block() {
        return Block { retry_after_ms, next: input.state };
    }
    if input.should_block_new_attempt() {
        let retry_after_ms = input.block_ms.max(0.0);
        let next = State { window_started_at: Some(input.now), sent_count: 0, blocked_until: Some(input.now + retry_after_ms) };
        return Block { retry_after_ms, next };
    }
    Allow {
        next: if input.is_window_expired() {
            State { window_started_at: Some(input.now), sent_count: 1, blocked_until: None }
        } else {
            State { window_started_at, sent_count: sent_count + 1, blocked_until: None }
        },
    }
}
use MessageLocalSendRateLimitState as State;

#[cfg(test)]
mod tests {
    use super::*;
    use MessageLocalSendRateLimitDecision::*;

    #[test]
    fn five_in_two_seconds_and_then_three_seconds_of_rest() {
        let mut state = State::default();
        let input = |state, now| MessageLocalSendRateLimitInput { state, now, max_sends: 5, window_ms: 2000.0, block_ms: 3000.0 };
        for i in 0..5 {
            let Allow { next } = resolve_message_local_send_rate_limit_decision(input(state, 1000.0 + f64::from(i))) else { panic!() };
            state = next;
        }
        assert_eq!(state, State { window_started_at: Some(1000.0), sent_count: 5, blocked_until: None });
        assert_eq!(get_message_local_send_wait_ms(input(state, 1500.0)), 1500.0);
        let Block { retry_after_ms, next } = resolve_message_local_send_rate_limit_decision(input(state, 1500.0)) else { panic!() };
        assert_eq!((retry_after_ms, next.blocked_until, next.sent_count), (3000.0, Some(4500.0), 0));
        // Trying again does not make it longer.
        assert_eq!(resolve_message_local_send_rate_limit_decision(input(next, 2500.0)), Block { retry_after_ms: 2000.0, next });
        assert_eq!(get_message_local_send_wait_ms(input(next, 4500.0)), 0.0);
        let after = resolve_message_local_send_rate_limit_decision(input(next, 4500.0));
        assert_eq!(after, Allow { next: State { window_started_at: Some(4500.0), sent_count: 1, blocked_until: None } });
        // The old window has ended by itself.
        let after = resolve_message_local_send_rate_limit_decision(input(state, 3000.0));
        assert_eq!(after, Allow { next: State { window_started_at: Some(3000.0), sent_count: 1, blocked_until: None } });
    }
}
