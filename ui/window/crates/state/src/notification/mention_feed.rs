// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/state/MentionFeed.ts

#[derive(Default)]
pub struct MentionFeedStore {}

rx::store!(pub fn mention_feed() -> MentionFeedStore = MentionFeedStore::default(););
