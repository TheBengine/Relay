// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/SettingsConstants.tsx, with the tabs that
// fluxer_app/src/relay/settings/RelaySettingsTabs.tsx adds

// Without the tabs that this window never shows: premium, connections, applications, the desktop app's own.

use super::advanced_settings_categories::{advanced_settings_tag_label, is_advanced_settings_category_section_id};
use super::settings_navigation_groups::ACCOUNT_NESTED_TAB_TYPES;
use super::settings_section_registry::get_section_definition;
use super::settings_visibility::should_show_claimed_account_settings;
use super::Tab;
use icons::{
    ArrowsClockwiseIcon, BellIcon, ChatCircleIcon, DatabaseIcon, DevicesIcon, EyeSlashIcon, GearIcon, IconRef, KeyboardIcon,
    LifebuoyIcon, LockKeyIcon, MicrophoneIcon, PaintBrushIcon, PersonSimpleCircleIcon, ProhibitIcon, ShareNetworkIcon, ShieldIcon,
    SwatchesIcon, TranslateIcon, UserIcon, Weight,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsTabCategory {
    UserSettings,
    AppSettings,
}

impl SettingsTabCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::UserSettings => "Your account",
            Self::AppSettings => "App settings",
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct SettingsTab {
    /// `type`
    pub kind: Tab,
    pub category: SettingsTabCategory,
    pub label: &'static str,
    pub icon: IconRef,
    pub icon_weight: Option<Weight>,
}

/// By category, in the order of the menu.
pub type GroupedTabs = Vec<(SettingsTabCategory, Vec<SettingsTab>)>;

fn all_tabs() -> [SettingsTab; 20] {
    use SettingsTabCategory::{AppSettings, UserSettings};
    let tab = |kind, category, label, icon| SettingsTab { kind, category, label, icon, icon_weight: None };
    [
        tab("my_profile", UserSettings, "Profile", UserIcon::ICON),
        tab("account_security", UserSettings, "Account", ShieldIcon::ICON),
        tab("privacy_safety", UserSettings, "Privacy", EyeSlashIcon::ICON),
        tab("relay_encryption", UserSettings, "Encryption", LockKeyIcon::ICON),
        tab("blocked_users", UserSettings, "Blocked users", ProhibitIcon::ICON),
        tab("devices", UserSettings, "Devices", DevicesIcon::ICON),
        tab("appearance", AppSettings, "Appearance", PaintBrushIcon::ICON),
        tab("themes", AppSettings, "Themes", SwatchesIcon::ICON),
        tab("notifications", AppSettings, "Notifications", BellIcon::ICON),
        tab("chat_settings", AppSettings, "Chat", ChatCircleIcon::ICON),
        tab("voice_video", AppSettings, "Voice & video", MicrophoneIcon::ICON),
        tab("relay_connections", AppSettings, "Network", ShareNetworkIcon::ICON),
        tab("accessibility", AppSettings, "Accessibility", PersonSimpleCircleIcon::ICON),
        SettingsTab { icon_weight: Some(Weight::Bold), ..tab("language", AppSettings, "Language", TranslateIcon::ICON) },
        tab("keybinds", AppSettings, "Keybinds", KeyboardIcon::ICON),
        tab("advanced_settings", AppSettings, "Advanced", GearIcon::ICON),
        tab("relay_storage", AppSettings, "Storage", DatabaseIcon::ICON),
        tab("relay_updates", AppSettings, "Updates", ArrowsClockwiseIcon::ICON),
        tab("relay_help", AppSettings, "Help", LifebuoyIcon::ICON),
        // Never in the list; its name stands in paths to it.
        tab("authorized_apps", UserSettings, "Authorised apps", icons::RobotIcon::ICON),
    ]
}

/// The tab of that name, also one inside "Account".
pub fn get_user_settings_tab(kind: &str) -> Option<SettingsTab> {
    all_tabs().into_iter().find(|tab| tab.kind == kind)
}

pub fn get_user_settings_tab_label(kind: &str) -> &'static str {
    get_user_settings_tab(kind).map(|tab| tab.label).unwrap_or_default()
}

pub fn get_user_settings_section_label(section: &str, tab: Option<&str>) -> Option<&'static str> {
    if tab == Some("advanced_settings") && is_advanced_settings_category_section_id(section) {
        return section.strip_prefix("advanced-settings-").map(advanced_settings_tag_label);
    }
    get_section_definition(section, tab).map(|section| section.label)
}

/// `User settings > Chat > Display`
pub fn format_user_settings_path(tab: &str, section: Option<&str>) -> String {
    let section = section.and_then(|section| get_user_settings_section_label(section, Some(tab)));
    let parts = [Some("User settings"), Some(get_user_settings_tab_label(tab)), section];
    parts.into_iter().flatten().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" > ")
}

pub fn get_settings_tabs() -> Vec<SettingsTab> {
    let hidden = |tab: &SettingsTab| tab.kind == "my_profile" && !should_show_claimed_account_settings();
    all_tabs().into_iter().filter(|tab| !ACCOUNT_NESTED_TAB_TYPES.contains(&tab.kind) && !hidden(tab)).collect()
}

pub fn group_settings_tabs(tabs: Vec<SettingsTab>) -> GroupedTabs {
    let mut groups: GroupedTabs = Vec::new();
    for tab in tabs {
        match groups.iter_mut().find(|(category, _)| *category == tab.category) {
            Some((_, tabs)) => tabs.push(tab),
            None => groups.push((tab.category, vec![tab])),
        }
    }
    groups
}
