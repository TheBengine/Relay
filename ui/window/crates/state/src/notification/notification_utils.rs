// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/utils/NotificationUtils.ts

//! The window decides when somebody is told; Relay's core shows it, with its own picture.

use super::sound::{sound, SoundType};
use super::sound_commands::play_sound;
use crate::navigation::router_utils::transition_to;
use crate::relay::relay_notifications;
use crate::{notification, streamer_mode};
use base::{tr, Str};

#[derive(Clone, Debug, Default)]
pub struct ShownNotification {
    pub title: Str,
    pub body: Str,
    pub url: Option<Str>,
    pub play_sound: bool,
}

/// `ensureDesktopNotificationClickHandler`
pub fn start() {
    std::mem::forget(relay_notifications::on_click(|url| {
        if let Some(url) = url.filter(|url| !url.is_empty()) {
            transition_to(url.to_owned());
        }
    }));
}

fn play_notification_sound(kind: SoundType) {
    if !streamer_mode().should_disable_notifications() && sound().is_sound_type_enabled(kind) {
        play_sound(kind, false);
    }
}
pub fn play_notification_sound_if_enabled() {
    play_notification_sound(SoundType::Message);
}
pub fn play_direct_message_notification_sound_if_enabled() {
    play_notification_sound(SoundType::DirectMessage);
}
pub fn play_same_channel_notification_sound_if_enabled() {
    play_notification_sound(SoundType::SameChannelMessage);
}

/// Relay needs no permission of a browser: notifications are on, and the first one says so.
pub fn request_permission() {
    notification().set_browser_notifications_enabled(true);
    play_notification_sound_if_enabled();
    show_notification(ShownNotification {
        title: tr!("Notifications are on"),
        body: tr!("This is how Relay tells you about new messages."),
        ..Default::default()
    });
}

pub fn show_notification(what: ShownNotification) {
    if streamer_mode().should_disable_notifications() {
        return;
    }
    if what.play_sound {
        play_notification_sound_if_enabled();
    }
    view::spawn(async move { drop(relay_notifications::show(&what.title, &what.body, what.url.as_deref()).await) });
}
