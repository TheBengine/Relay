// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/search_index/KeybindsIndex.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_metadata::Setting;

#[rustfmt::skip]
pub const ROWS: &[Setting] = &[
    Setting { id: "keybinds-shortcuts", tab: "keybinds", source_tab: None, section: None, source_section: None, label: "Keybinds", description: Some("Configure keybinds"), keywords: &["Keybinds", "Keybind", "Keyboard shortcuts", "Shortcuts", "Hotkeys", "Keyboard", "Keys", "Hotkey", "Shortcut", "Bind", "Bindings", "Quick switcher", "Mark read", "Mark as read", "Mark channel as read", "Bookmark", "Bookmark message", "Pin", "Pins popout", "Inbox", "Inbox popout", "Zoom in", "Zoom out", "Reload", "Navigate"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Setting { id: "keybinds-custom", tab: "keybinds", source_tab: None, section: None, source_section: None, label: "Custom keybinds", description: Some("Add custom keybinds, disable built-in keybinds, and sync keybind preferences"), keywords: &["Custom keybinds", "Add a keybind", "Reset to defaults", "Disable built-in keybinds", "Sync keybinds", "Keybind conflicts"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Setting { id: "keybinds-defaults", tab: "keybinds", source_tab: None, section: None, source_section: None, label: "Default keybinds", description: Some("Review the built-in keybinds by section"), keywords: &["Default keybinds", "Built-in keybinds", "Message keybinds", "Navigation keybinds", "Chat keybinds", "Voice and video keybinds"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Setting { id: "keybinds-ptt", tab: "keybinds", source_tab: None, section: None, source_section: None, label: "Push to talk key", description: Some("Set push to talk key"), keywords: &["Push to talk", "Keybind", "Shortcut", "Key"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Setting { id: "keybinds-mute", tab: "keybinds", source_tab: None, section: None, source_section: None, label: "Mute keybind", description: Some("Set mute keybind"), keywords: &["Mute", "Keybind", "Shortcut", "Toggle mute"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Setting { id: "keybinds-deafen", tab: "keybinds", source_tab: None, section: None, source_section: None, label: "Deafen keybind", description: Some("Set deafen keybind"), keywords: &["Deafen", "Deafen keybind", "Toggle deafen"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
];
