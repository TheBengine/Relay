// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/PollsRollout.ts

#[derive(Default)]
pub struct PollsRolloutStore {}

rx::store!(pub fn polls_rollout() -> PollsRolloutStore = PollsRolloutStore::default(););
