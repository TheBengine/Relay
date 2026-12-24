// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/MessageFetchStateMachine.ts

//! `resolveMessageFetchExecutionDecision` only serves the dev tool that lets requests fail; it is left out.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageFetchCacheHit {
    Jump,
    Before,
    After,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MessageFetchPreflightInput {
    pub has_in_flight_request: bool,
    pub account_transition_active: bool,
    pub should_block_for_gate: bool,
    pub cache_hit: Option<MessageFetchCacheHit>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageFetchPreflightDecision {
    UseInFlightRequest,
    WaitForAccountTransition,
    BlockForGate,
    UseCache { cache_hit: MessageFetchCacheHit },
    StartFetch,
}

pub fn resolve_message_fetch_preflight_decision(input: MessageFetchPreflightInput) -> MessageFetchPreflightDecision {
    use MessageFetchPreflightDecision::*;
    match input {
        MessageFetchPreflightInput { has_in_flight_request: true, .. } => UseInFlightRequest,
        MessageFetchPreflightInput { account_transition_active: true, .. } => WaitForAccountTransition,
        MessageFetchPreflightInput { should_block_for_gate: true, .. } => BlockForGate,
        MessageFetchPreflightInput { cache_hit: Some(cache_hit), .. } => UseCache { cache_hit },
        _ => StartFetch,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MessageFetchWindowTrustInput {
    pub connected_at_request: bool,
    pub connected_at_response: bool,
    pub epoch_at_request: u32,
    pub epoch_at_response: u32,
}

/// What came while the connection was away or another one may miss messages: it counts as a cached window.
pub fn resolve_message_fetch_window_cached(input: MessageFetchWindowTrustInput) -> bool {
    !input.connected_at_request || !input.connected_at_response || input.epoch_at_request != input.epoch_at_response
}
