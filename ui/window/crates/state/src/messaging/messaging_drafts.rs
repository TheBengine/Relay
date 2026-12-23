// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessagingDrafts.ts

#[derive(Default)]
pub struct MessagingDraftsStore {}

rx::store!(pub fn messaging_drafts() -> MessagingDraftsStore = MessagingDraftsStore::default(););
