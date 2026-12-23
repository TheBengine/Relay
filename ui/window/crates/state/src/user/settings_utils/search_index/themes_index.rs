// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/search_index/ThemesIndex.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_metadata::Setting;

#[rustfmt::skip]
pub const ROWS: &[Setting] = &[
    Setting { id: "themes-export-library", tab: "themes", source_tab: None, section: Some("share-and-back-up"), source_section: None, label: "Export library", description: None, keywords: &[], audience: None, tags: &["appearance"], added_at: None, badges: &[], is_visible: None },
    Setting { id: "themes-import-library", tab: "themes", source_tab: None, section: Some("share-and-back-up"), source_section: None, label: "Import library", description: None, keywords: &[], audience: None, tags: &["appearance"], added_at: None, badges: &[], is_visible: None },
    Setting { id: "themes-open-quick-css-editor", tab: "themes", source_tab: None, section: Some("quick-css"), source_section: None, label: "Open quick CSS editor", description: None, keywords: &["CSS editor", "Custom CSS"], audience: None, tags: &["appearance"], added_at: None, badges: &[], is_visible: None },
];
