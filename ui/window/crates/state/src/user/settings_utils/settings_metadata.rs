// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/SettingsMetadata.ts, section_registry/SectionRegistryTypes.ts
// and search_index/SearchIndexTypes.ts

use super::Tab;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Audience {
    Primary,
    Advanced,
    Developer,
}

/// `SectionDefinition`: a part of a tab that the menu and the search know.
pub struct Section {
    pub id: &'static str,
    pub tab: Tab,
    pub label: &'static str,
    pub description: Option<&'static str>,
    pub keywords: &'static [&'static str],
    pub is_advanced: bool,
    pub audience: Option<Audience>,
    pub tags: &'static [&'static str],
    pub added_at: Option<&'static str>,
    pub badges: &'static [&'static str],
    pub is_visible: Option<fn() -> bool>,
}

/// `SearchableSettingDescriptor`: a single setting that the search knows.
pub struct Setting {
    pub id: &'static str,
    pub tab: Tab,
    pub source_tab: Option<Tab>,
    pub section: Option<&'static str>,
    pub source_section: Option<&'static str>,
    pub label: &'static str,
    pub description: Option<&'static str>,
    pub keywords: &'static [&'static str],
    pub audience: Option<Audience>,
    pub tags: &'static [&'static str],
    pub added_at: Option<&'static str>,
    pub badges: &'static [&'static str],
    pub is_visible: Option<fn() -> bool>,
}

const SETTINGS_NEW_WINDOW_MS: f64 = 30.0 * 24.0 * 60.0 * 60.0 * 1000.0;

/// `added_at` is an ISO date; `user_created_at` in milliseconds.
pub fn is_settings_item_new(added_at: Option<&str>, now: f64, user_created_at: Option<f64>) -> bool {
    let Some(added) = added_at.and_then(base::wire::When::parse).map(base::wire::When::ms) else { return false };
    added <= now && user_created_at.is_none_or(|created| created < added) && now - added <= SETTINGS_NEW_WINDOW_MS
}

pub fn is_settings_item_experimental(badges: &[&str]) -> bool {
    badges.contains(&"experimental")
}

pub fn get_settings_audience(audience: Option<Audience>, id: &str, is_advanced: bool) -> Audience {
    match audience {
        Some(audience) => audience,
        None if is_advanced || id.starts_with("advanced-") => Audience::Advanced,
        None => Audience::Primary,
    }
}
