// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/section_registry/GeneralSettingsSections.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_metadata::Section;

#[rustfmt::skip]
pub const ROWS: &[Section] = &[
    Section { id: "profile-customization", tab: "my_profile", label: "Profile customization", description: None, keywords: &[], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "profile-badges", tab: "my_profile", label: "Badges", description: None, keywords: &[], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "blocked-users", tab: "blocked_users", label: "Blocked users", description: None, keywords: &[], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "signed-in-devices", tab: "devices", label: "Signed-in devices", description: None, keywords: &[], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "language-settings", tab: "language", label: "Interface language", description: None, keywords: &["Language settings"], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "regional-format", tab: "language", label: "Regional format", description: None, keywords: &[], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "time-format", tab: "language", label: "Time format", description: None, keywords: &[], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "date-format", tab: "language", label: "Date format", description: None, keywords: &[], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "spellcheck", tab: "language", label: "Spellcheck", description: None, keywords: &[], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Section { id: "desktop-window", tab: "desktop_settings", label: "Desktop window", description: None, keywords: &[], is_advanced: false, audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
];
