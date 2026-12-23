// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/state/ThreadSubscriptions.ts

#[derive(Default)]
pub struct ThreadSubscriptionsStore {}

rx::store!(pub fn thread_subscriptions() -> ThreadSubscriptionsStore = ThreadSubscriptionsStore::default(););
