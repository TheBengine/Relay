// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/search_index/AccountSecurityIndex.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_visibility::{should_show_claimed_account_settings, should_show_email_account_settings};
use crate::user::settings_utils::settings_metadata::Setting;

#[rustfmt::skip]
pub const ROWS: &[Setting] = &[
    Setting { id: "account-email", tab: "account_security", source_tab: None, section: Some("account"), source_section: None, label: "Email", description: Some("Change your email address"), keywords: &["Email", "Mail", "Address", "Contact"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: Some(should_show_email_account_settings) },
    Setting { id: "account-password", tab: "account_security", source_tab: None, section: Some("account"), source_section: None, label: "Password", description: Some("Change your password"), keywords: &["Password", "Credentials", "Login", "Security", "Change password"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: Some(should_show_claimed_account_settings) },
];
