// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/utils/MessageNotificationLevel.ts

use base::constants::notification_constants::message_notifications::{ALL_MESSAGES, NO_MESSAGES};

pub fn should_notify_at_level(level: i64, muted: bool, mentioned: bool) -> bool {
    match level {
        NO_MESSAGES => false,
        ALL_MESSAGES if !muted => true,
        _ => mentioned,
    }
}
