// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/SettingsSectionRegistry.ts

use super::section_registry::ALL;
use super::settings_metadata::Section;

pub fn get_all_section_definitions() -> impl Iterator<Item = &'static Section> {
    ALL.iter().copied().flatten()
}

pub(super) fn is_section_visible(section: &Section) -> bool {
    section.is_visible.is_none_or(|visible| visible())
}

pub fn get_sections_for_tab(tab: &str) -> Vec<&'static Section> {
    get_all_section_definitions().filter(|section| section.tab == tab && is_section_visible(section)).collect()
}

pub fn tab_has_multiple_linkable_sections(tab: &str) -> bool {
    get_sections_for_tab(tab).len() > 1
}

pub fn get_section_definition(id: &str, tab: Option<&str>) -> Option<&'static Section> {
    get_all_section_definitions().find(|section| section.id == id && tab.is_none_or(|tab| section.tab == tab))
}

pub fn is_section_id_valid(id: &str, tab: Option<&str>) -> bool {
    get_section_definition(id, tab).is_some()
}
