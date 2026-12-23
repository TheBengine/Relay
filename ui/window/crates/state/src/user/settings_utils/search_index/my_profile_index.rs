// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/search_index/MyProfileIndex.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_visibility::should_show_claimed_account_settings;
use crate::user::settings_utils::settings_metadata::Setting;

#[rustfmt::skip]
pub const ROWS: &[Setting] = &[
    Setting { id: "profile-avatar", tab: "my_profile", source_tab: None, section: None, source_section: None, label: "Avatar", description: Some("Change your profile picture"), keywords: &["Avatar", "Profile picture", "Photo", "Image", "Picture"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: Some(should_show_claimed_account_settings) },
    Setting { id: "profile-banner", tab: "my_profile", source_tab: None, section: None, source_section: None, label: "Banner", description: Some("Customise your profile banner"), keywords: &["Banner", "Cover", "Header", "Background"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: Some(should_show_claimed_account_settings) },
    Setting { id: "profile-username", tab: "my_profile", source_tab: None, section: None, source_section: None, label: "Username", description: Some("Change your username"), keywords: &["Username", "Name", "Display name", "User", "Handle", "Tag"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: Some(should_show_claimed_account_settings) },
    Setting { id: "profile-display-name", tab: "my_profile", source_tab: None, section: None, source_section: None, label: "Display name", description: Some("Change the name shown on your global profile"), keywords: &["Display name", "Global name", "Profile name", "Name"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: Some(should_show_claimed_account_settings) },
    Setting { id: "profile-type", tab: "my_profile", source_tab: None, section: None, source_section: None, label: "Profile type", description: Some("Switch between your global profile and per-community profiles"), keywords: &["Profile type", "Global profile", "Community profile", "Per-community profile"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: Some(should_show_claimed_account_settings) },
    Setting { id: "profile-community-nickname", tab: "my_profile", source_tab: None, section: None, source_section: None, label: "Community nickname", description: Some("Change your nickname for a community profile"), keywords: &["Nickname", "Community nickname", "Profile nickname", "Per-community profile"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: Some(should_show_claimed_account_settings) },
    Setting { id: "profile-bio", tab: "my_profile", source_tab: None, section: None, source_section: None, label: "Bio", description: Some("Edit your profile bio"), keywords: &["About me", "Description", "Biography", "About"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: Some(should_show_claimed_account_settings) },
    Setting { id: "profile-accent-color", tab: "my_profile", source_tab: None, section: None, source_section: None, label: "Accent colour", description: Some("Choose your profile accent colour"), keywords: &["Accent", "Colour", "Theme colour", "Profile colour"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: Some(should_show_claimed_account_settings) },
    Setting { id: "profile-pronouns", tab: "my_profile", source_tab: None, section: None, source_section: None, label: "Pronouns", description: Some("Set your pronouns"), keywords: &["Pronouns", "Identity", "He", "She", "They"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: Some(should_show_claimed_account_settings) },
];
