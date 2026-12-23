// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/search_index/DevicesIndex.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_metadata::Setting;

#[rustfmt::skip]
pub const ROWS: &[Setting] = &[
    Setting { id: "devices-sessions", tab: "account_security", source_tab: None, section: Some("security"), source_section: None, label: "My devices", description: Some("View devices that are signed in to your account"), keywords: &["Devices", "Sessions", "Login", "Active", "Signed in", "Current device", "Other devices", "Linked devices"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Setting { id: "devices-logout-all", tab: "account_security", source_tab: None, section: Some("security"), source_section: None, label: "Sign out all other devices", description: Some("Sign out other devices from your account"), keywords: &["Sign out", "Logout", "Log out", "Devices", "Sessions", "Revoke device"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
];
