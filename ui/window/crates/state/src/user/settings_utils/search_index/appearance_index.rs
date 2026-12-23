// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/search_index/AppearanceIndex.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_metadata::{Audience, Setting};

#[rustfmt::skip]
pub const ROWS: &[Setting] = &[
    Setting { id: "appearance-show-neko", tab: "appearance", source_tab: None, section: Some("interface"), source_section: None, label: "Show Neko", description: Some("Neko cat that chases your cursor"), keywords: &["Neko", "chat input"], audience: Some(Audience::Advanced), tags: &["appearance", "chat"], added_at: None, badges: &[], is_visible: None },
    Setting { id: "appearance-keep-neko-still", tab: "appearance", source_tab: None, section: Some("interface"), source_section: None, label: "Keep Neko still", description: Some("Stop Neko from chasing your cursor while keeping it draggable and interactive."), keywords: &["Neko", "Still Neko", "Static Neko"], audience: Some(Audience::Advanced), tags: &["appearance", "chat"], added_at: None, badges: &[], is_visible: None },
    Setting { id: "appearance-hide-keyboard-hints", tab: "appearance", source_tab: None, section: Some("interface"), source_section: None, label: "Keyboard hints", description: Some("Keybind hints in tooltips"), keywords: &["Hide keyboard hints", "Tooltip keybinds", "Keybind badges"], audience: Some(Audience::Advanced), tags: &["appearance"], added_at: None, badges: &[], is_visible: None },
    Setting { id: "appearance-enable-favorites", tab: "appearance", source_tab: None, section: Some("channel-list"), source_section: None, label: "Enable favourites", description: Some("Show favourites throughout the app"), keywords: &["Favourite channels", "Starred channels"], audience: Some(Audience::Advanced), tags: &["appearance"], added_at: None, badges: &[], is_visible: None },
    Setting { id: "appearance-voice-channel-join-behavior", tab: "appearance", source_tab: None, section: Some("interface"), source_section: None, label: "Voice channel join behaviour", description: Some("Confirmation or double-click for community voice joins"), keywords: &["Confirm before joining voice channels", "Voice channel confirmation", "Confirm voice join", "Join voice", "Voice channel", "Community voice", "Two clicks"], audience: Some(Audience::Advanced), tags: &["appearance", "voice"], added_at: None, badges: &[], is_visible: None },
];
