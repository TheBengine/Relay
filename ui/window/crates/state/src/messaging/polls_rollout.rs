// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/PollsRollout.ts

use base::{tr, Id, Str};

/// Shown when the server refuses to send a poll.
pub fn polls_unavailable_descriptor() -> Str {
    tr!("Polls aren't available for your account.")
}

#[derive(Default)]
pub struct PollsRolloutStore {}

/// Making polls is an experiment of Fluxer's own service (`/experiments`), which Relay does not answer:
/// without an answer the source says no.
impl PollsRolloutStore {
    pub fn enabled(&self) -> bool {
        false
    }
    pub fn is_active_in(&self, _guild_id: Option<Id>) -> bool {
        false
    }
    /// The source asks for its experiments again.
    pub fn handle_unavailable(&self) {}
}

rx::store!(pub fn polls_rollout() -> PollsRolloutStore = PollsRolloutStore::default(););
