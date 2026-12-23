// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/search_index/AdvancedSettingsIndex.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_visibility::is_native_windows;
use crate::user::settings_utils::settings_metadata::{Audience, Setting};

#[rustfmt::skip]
pub const ROWS: &[Setting] = &[
    Setting { id: "advanced-windows-fluxer-sans", tab: "advanced_settings", source_tab: None, section: None, source_section: None, label: "Use Fluxer Sans on Windows", description: Some("Show text in Fluxer Sans, the previous default font, instead of the Windows system font"), keywords: &["Fonts", "Segoe UI"], audience: Some(Audience::Advanced), tags: &["appearance"], added_at: None, badges: &[], is_visible: Some(is_native_windows) },
    Setting { id: "advanced-unread-badge-customization", tab: "advanced_settings", source_tab: None, section: None, source_section: None, label: "Unread badge customization", description: Some("Opt into experimental per-community and per-channel unread badge controls"), keywords: &["Unread badges", "Community badges", "Channel badges", "Experimental"], audience: Some(Audience::Advanced), tags: &["notifications"], added_at: Some("2026-06-04T00:00:00.000Z"), badges: &["experimental"], is_visible: None },
    Setting { id: "advanced-hide-blocked-messages", tab: "advanced_settings", source_tab: None, section: None, source_section: None, label: "Hide messages from blocked users", description: Some("Messages from people you've blocked don't show up in channels at all"), keywords: &["Blocked users", "Blocked messages", "Experimental"], audience: Some(Audience::Advanced), tags: &["chat"], added_at: Some("2026-10-24T00:00:00.000Z"), badges: &["experimental"], is_visible: None },
];
