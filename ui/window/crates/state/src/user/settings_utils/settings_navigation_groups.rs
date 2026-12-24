// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/SettingsNavigationGroups.ts

use super::Tab;

pub const PROFILE_SETTINGS_TAB: Tab = "my_profile";
pub const ACCOUNT_SETTINGS_TAB: Tab = "account_security";
pub const ACCOUNT_NESTED_TAB_TYPES: [Tab; 3] = ["authorized_apps", "blocked_users", "devices"];

/// Not in the menu: the profile is the card above it, the others are parts of "Account".
pub fn is_hidden_in_primary_nav(tab: &str) -> bool {
    tab == PROFILE_SETTINGS_TAB || is_account_nested_settings_tab(tab)
}

pub fn is_account_nested_settings_tab(tab: &str) -> bool {
    ACCOUNT_NESTED_TAB_TYPES.contains(&tab)
}

pub fn get_account_section_for_nested_tab(tab: Option<&str>) -> Option<&'static str> {
    match tab? {
        "authorized_apps" | "devices" => Some("security"),
        "blocked_users" => Some("blocked_users"),
        _ => None,
    }
}

pub fn get_account_section_for_legacy_section(section: Option<&str>) -> Option<&'static str> {
    match section? {
        "authorized_apps" | "authorized-applications" | "security" | "devices" | "signed-in-devices" => Some("security"),
        "blocked_users" | "blocked-users" => Some("blocked_users"),
        _ => None,
    }
}
