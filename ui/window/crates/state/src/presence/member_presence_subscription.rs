// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/presence/state/MemberPresenceSubscription.ts

#[derive(Default)]
pub struct MemberPresenceSubscriptionStore {}

rx::store!(pub fn member_presence_subscription() -> MemberPresenceSubscriptionStore = MemberPresenceSubscriptionStore::default(););
