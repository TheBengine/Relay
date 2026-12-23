// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils

//! What the settings hold: their tabs, the parts of each tab, and the search over all of it. Tabs go by the
//! source's names (`"voice_video"`). The two folders are tables written by `scripts/settings_tables.mjs`; it
//! leaves out what the window does not have (`relay/settings/RelayHidden.ts`, premium, applications).

pub mod advanced_settings_categories;
mod search_index;
mod section_registry;
pub mod settings_constants;
pub mod settings_metadata;
pub mod settings_navigation_groups;
pub mod settings_search_index;
pub mod settings_section_registry;
pub mod settings_tab_components;
pub mod settings_tab_filters;
pub mod settings_visibility;

/// `UserSettingsTabType`
pub type Tab = &'static str;
