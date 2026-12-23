// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/search_index/LanguageIndex.ts
// Written by scripts/settings_tables.mjs. Do not edit.

use crate::user::settings_utils::settings_metadata::Setting;

#[rustfmt::skip]
pub const ROWS: &[Setting] = &[
    Setting { id: "language-locale", tab: "language", source_tab: None, section: Some("language-settings"), source_section: None, label: "Language", description: Some("Choose your language"), keywords: &["Language", "Locale", "Translation", "Localisation"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Setting { id: "language-regional-format", tab: "language", source_tab: None, section: Some("regional-format"), source_section: None, label: "Regional format", description: Some("Choose how dates, times and numbers are written"), keywords: &["Regional format", "Region", "Number format", "Locale", "System time format", "Browser time format"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Setting { id: "language-time-format", tab: "language", source_tab: None, section: Some("time-format"), source_section: None, label: "Time format", description: Some("Choose how times are displayed throughout the app"), keywords: &["Time format", "Time", "Twelve-hour", "Twenty-four-hour", "Morning time", "Evening time", "Clock", "Military time", "Locale time format"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Setting { id: "language-date-format", tab: "language", source_tab: None, section: Some("date-format"), source_section: None, label: "Date format", description: Some("Choose the order of day, month and year in dates"), keywords: &["Date format", "Date order", "ISO 8601"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
    Setting { id: "language-spellcheck", tab: "language", source_tab: None, section: Some("spellcheck"), source_section: None, label: "Spellcheck", description: Some("Configure spellcheck, dictionaries, and personal words"), keywords: &["Spellcheck", "Spellcheck", "Spelling", "Dictionary", "Dictionaries", "Personal dictionary", "Automatic language detection", "Misspelled words"], audience: None, tags: &[], added_at: None, badges: &[], is_visible: None },
];
