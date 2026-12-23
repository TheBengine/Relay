// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/state/MentionFrecency.ts

#[derive(Default)]
pub struct MentionFrecencyStore {}

rx::store!(pub fn mention_frecency() -> MentionFrecencyStore = MentionFrecencyStore::default(););
