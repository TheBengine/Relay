// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/section_registry/NotificationsSections.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_metadata::Section;

#[rustfmt::skip]
pub const ROWS: &[Section] = &[
    Section { id: "notifications", tab: "notifications", label: "General", description: None, keywords: &["Notifications", "Desktop", "Alerts", "Popup", "Toast", "Mentions", "Ping", "@", "Notify", "DM", "Direct message", "Private message", "Unread", "Unread badge", "Unread message badge", "App icon badge", "Message badge", "Dock badge", "Taskbar badge", "Browser notifications", "Enable notifications", "Push subscription"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "mention-preference", tab: "notifications", label: "Mention preference", description: Some("Decide whether replies @mention you by default"), keywords: &["Mention", "Mentions", "Reply", "Replies", "Reply mention", "@mention", "Ping", "Ping on reply", "Notification", "Notify", "Notify on reply"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "sounds", tab: "notifications", label: "Sounds", description: None, keywords: &["Sounds", "Audio", "Notification sound", "Alert sound", "Mute", "Message sound", "Sound effect", "New message", "Call", "Ring", "Ringtone", "Incoming call", "Disable sounds", "Mute all", "Silence", "Quiet", "Mute notifications", "Custom sounds", "Upload sound", "Custom notification", "Custom ringtone", "MP3", "WAV", "Volume", "Master volume", "Sound volume", "Output volume", "Per-sound volume", "Deafen", "Voice deafen", "Stream", "Screen share sound"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "text-to-speech", tab: "notifications", label: "Text-to-speech notifications", description: None, keywords: &["TTS", "Text-to-speech", "Speech", "Narration", "Read aloud", "Accessibility", "/tts", "TTS command", "Speech command", "Playback", "Auto narration", "Automatic", "Speak messages", "Read messages", "Narrate"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
];
