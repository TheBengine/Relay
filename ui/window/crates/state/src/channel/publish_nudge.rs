// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/PublishNudge.ts

#[derive(Default)]
pub struct PublishNudgeStore {}

rx::store!(pub fn publish_nudge() -> PublishNudgeStore = PublishNudgeStore::default(););
