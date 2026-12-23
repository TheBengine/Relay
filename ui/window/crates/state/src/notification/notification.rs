// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/Notification.ts and commands/NotificationCommands.tsx

//! What the person chose about notifications. Showing them when a message comes is not here yet.

use rx::Obs;

/// `TTSNotificationMode`, by the numbers it is stored with.
pub mod tts_notification_mode {
    pub const FOR_ALL_CHANNELS: u8 = 0;
    pub const FOR_CURRENT_CHANNEL: u8 = 1;
    pub const NEVER: u8 = 2;
}

pub struct NotificationStore {
    browser_notifications_enabled: Obs<bool>,
    unread_message_badge_enabled: Obs<bool>,
    tts_notification_mode: Obs<u8>,
}
impl Default for NotificationStore {
    fn default() -> Self {
        Self {
            browser_notifications_enabled: Obs::new(false),
            unread_message_badge_enabled: Obs::new(true),
            tts_notification_mode: Obs::new(tts_notification_mode::NEVER),
        }
    }
}

rx::store!(pub fn notification() -> NotificationStore = NotificationStore::default(););

impl NotificationStore {
    pub fn browser_notifications_enabled(&self) -> bool {
        self.browser_notifications_enabled.get()
    }
    /// Relay shows the notifications itself, so there is no permission to ask the browser for.
    pub fn set_browser_notifications_enabled(&self, enabled: bool) {
        self.browser_notifications_enabled.set(enabled);
    }
    pub fn unread_message_badge_enabled(&self) -> bool {
        self.unread_message_badge_enabled.get()
    }
    pub fn set_unread_message_badge_enabled(&self, enabled: bool) {
        self.unread_message_badge_enabled.set(enabled);
    }
    pub fn tts_notification_mode(&self) -> u8 {
        self.tts_notification_mode.get()
    }
    pub fn set_tts_notification_mode(&self, mode: u8) {
        self.tts_notification_mode.set(mode);
    }
}

pub fn start() {
    let store = notification();
    host::storage::persist("Notification")
        .field("browserNotificationsEnabled", &store.browser_notifications_enabled)
        .field("unreadMessageBadgeEnabled", &store.unread_message_badge_enabled)
        .field("ttsNotificationMode", &store.tts_notification_mode)
        .start();
}
