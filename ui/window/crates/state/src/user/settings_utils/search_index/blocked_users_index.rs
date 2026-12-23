// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/search_index/BlockedUsersIndex.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_metadata::Setting;

#[rustfmt::skip]
pub const ROWS: &[Setting] = &[
    Setting { id: "blocked-users", tab: "account_security", source_tab: None, section: Some("blocked_users"), source_section: None, label: "Blocked users", description: Some("Manage blocked users"), keywords: &["Blocked", "Block", "Users", "Unblock"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
];
