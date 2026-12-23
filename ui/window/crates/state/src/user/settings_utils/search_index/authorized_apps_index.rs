// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/search_index/AuthorizedAppsIndex.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_metadata::Setting;

#[rustfmt::skip]
pub const ROWS: &[Setting] = &[
    Setting { id: "authorized-apps", tab: "account_security", source_tab: None, section: Some("security"), source_section: None, label: "Authorized apps", description: Some("Manage authorized applications"), keywords: &["Applications", "Authorized", "Authorization", "Permissions", "Third party", "Integrations"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
];
