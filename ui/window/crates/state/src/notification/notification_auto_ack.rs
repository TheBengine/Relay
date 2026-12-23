// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/state/NotificationAutoAck.ts

#[derive(Default)]
pub struct NotificationAutoAckStore {}

rx::store!(pub fn notification_auto_ack() -> NotificationAutoAckStore = NotificationAutoAckStore::default(););
