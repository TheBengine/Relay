// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/search_index/ClientDeveloperSettingsIndex.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_metadata::{Audience, Setting};

#[rustfmt::skip]
pub const ROWS: &[Setting] = &[
    Setting { id: "client-developer-mode", tab: "advanced_settings", source_tab: None, section: None, source_section: None, label: "Developer mode", description: Some("Enable developer mode"), keywords: &["Developer", "Developer mode", "Debug", "Copy identifier"], audience: Some(Audience::Advanced), tags: &["developer"], added_at: None, badges: &[], is_visible: None },
];
