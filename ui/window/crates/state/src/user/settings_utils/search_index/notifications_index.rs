// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/search_index/NotificationsIndex.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_metadata::Setting;

#[rustfmt::skip]
pub const ROWS: &[Setting] = &[
    Setting { id: "notifications-unread-badge", tab: "notifications", source_tab: None, section: Some("notifications"), source_section: None, label: "Enable unread message badge", description: Some("Show a red badge on the app icon when you have unread messages"), keywords: &["Unread", "Unread badge", "Unread message badge", "Application icon badge", "Message badge", "Dock badge", "Taskbar badge"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Setting { id: "notifications-master-volume", tab: "notifications", source_tab: None, section: Some("sounds"), source_section: None, label: "Master volume", description: Some("Adjust the master volume for all notification sounds"), keywords: &["Volume", "Master volume", "Output volume", "Sound volume", "Notification volume"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
];
