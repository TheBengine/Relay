// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/advanced_settings_tab/AdvancedSettingsCategories.ts

use super::settings_metadata::is_settings_item_new;
use super::settings_search_index::{get_advanced_setting_items, SearchableSettingItem};

pub const ADVANCED_SETTINGS_TAG_ORDER: [&str; 10] =
    ["account", "privacy", "appearance", "accessibility", "chat", "media", "voice", "notifications", "desktop", "developer"];

pub fn advanced_settings_tag_label(tag: &str) -> &'static str {
    match tag {
        "account" => "Account",
        "privacy" => "Privacy",
        "appearance" => "Appearance",
        "accessibility" => "Accessibility",
        "chat" => "Chat",
        "media" => "Media",
        "voice" => "Voice",
        "notifications" => "Notifications",
        "desktop" => "Desktop",
        "developer" => "Developer",
        _ => "",
    }
}

pub fn get_advanced_settings_category_section_id(tag: &str) -> String {
    format!("advanced-settings-{tag}")
}

pub fn is_advanced_settings_category_section_id(section: &str) -> bool {
    section.strip_prefix("advanced-settings-").is_some_and(|tag| ADVANCED_SETTINGS_TAG_ORDER.contains(&tag))
}

pub fn get_advanced_settings_category(item: &SearchableSettingItem) -> &'static str {
    if let Some(tag) = ADVANCED_SETTINGS_TAG_ORDER.into_iter().find(|tag| item.tags.contains(tag)) {
        return tag;
    }
    match item.source_tab {
        "privacy_safety" | "authorized_apps" | "blocked_users" => "privacy",
        "appearance" | "themes" => "appearance",
        "accessibility" => "accessibility",
        "chat_settings" => "chat",
        "voice_video" => "voice",
        "notifications" => "notifications",
        "desktop_settings" => "desktop",
        "client_developer_settings" => "developer",
        _ => "account",
    }
}

/// The items by category, in the order of the page.
pub fn group_advanced_items_by_category(items: &[SearchableSettingItem]) -> Vec<(&'static str, Vec<SearchableSettingItem>)> {
    let of = |tag| items.iter().filter(|item| get_advanced_settings_category(item) == tag).cloned().collect::<Vec<_>>();
    ADVANCED_SETTINGS_TAG_ORDER.into_iter().map(|tag| (tag, of(tag))).filter(|(_, items)| !items.is_empty()).collect()
}

/// The categories that "Advanced" shows: those with something that is not new (what is new stands at its top).
pub fn get_advanced_settings_tags(now: f64, user_created_at: Option<f64>) -> Vec<&'static str> {
    let items = get_advanced_setting_items();
    let present: Vec<_> = items
        .iter()
        .filter(|item| !is_settings_item_new(item.added_at, now, user_created_at))
        .map(get_advanced_settings_category)
        .collect();
    ADVANCED_SETTINGS_TAG_ORDER.into_iter().filter(|tag| present.contains(tag)).collect()
}
