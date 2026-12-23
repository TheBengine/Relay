// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/keybinds_tab/DefaultKeybindsList.tsx

use super::actions::{entry_matches_query, normalize_query, partition_merged_rows};
use super::default_shortcut_row::DefaultShortcutRow;
use crate::said;
use base::tr;
use css::KeybindsTab as styles;
use shared::keybind_sections::{sort_by_section_display_order, DEFAULT_KEYBIND_SECTIONS};
use state::input::input_keybind::{input_keybind, KeybindSection};
use state::input::keybind_resolution::{is_active_custom_keybind, is_builtin_disable_marker};
use state::user::user_message_descriptors as texts;
use view::prelude::*;

fn section_label(section: KeybindSection) -> Str {
    match section {
        KeybindSection::Defaults => texts::default_shortcuts_descriptor(),
        KeybindSection::Messages => tr!("Messages"),
        KeybindSection::Navigation => tr!("Navigation"),
        KeybindSection::DragAndDrop => tr!("Drag and drop"),
        KeybindSection::Chat => texts::messages_and_media_descriptor(),
        KeybindSection::VoiceAndVideo => tr!("Voice and video"),
        KeybindSection::Accounts => tr!("Accounts"),
        KeybindSection::Misc => tr!("Miscellaneous"),
    }
}

#[component]
pub fn DefaultKeybindsList(search_query: Str) -> Node {
    let customs = input_keybind().get_custom_keybinds();
    let overridden: Vec<_> = customs.iter().filter(|entry| is_active_custom_keybind(entry)).filter_map(|entry| entry.command()).collect();
    let is_off = |entry: &&_| !is_active_custom_keybind(entry) && is_builtin_disable_marker(entry);
    let disabled: Vec<_> = customs.iter().filter(is_off).filter_map(|entry| entry.command()).collect();
    let query = normalize_query(&search_query);
    let defaults = input_keybind().get_defaults();
    let shown: Vec<_> = defaults.iter().filter(|entry| !entry.hide_from_defaults && entry_matches_query(entry, &query)).cloned().collect();
    if shown.is_empty() && !query.is_empty() {
        return jsx! {
            <div className={styles::defaultsList} data-flx="user.keybinds-tab.default-keybinds-list.defaults-list">
                <div className={styles::emptyState} data-flx="user.keybinds-tab.default-keybinds-list.empty-state">
                    {said("No keybinds match that search.")}
                </div>
            </div>
        };
    }
    let sections = DEFAULT_KEYBIND_SECTIONS.into_iter().filter_map(|section| {
        let mut entries: Vec<_> = shown.iter().filter(|entry| entry.section == section).cloned().collect();
        sort_by_section_display_order(section, &mut entries);
        (!entries.is_empty()).then(|| {
            let rows = partition_merged_rows(entries).into_iter().enumerate().map(|(index, row)| {
                let key = row.iter().map(|entry| entry.action.as_str()).collect::<Vec<_>>().join("-");
                jsx! { <DefaultShortcutRow key={format!("{key}-{index}")} row={row} overridden={overridden.clone()} disabled={disabled.clone()} /> }
            });
            jsx! {
                <div className={styles::defaultsSection} key={section as i32} data-flx="user.keybinds-tab.default-keybinds-list.defaults-section">
                    <div className={styles::defaultsSectionTitle} data-flx="user.keybinds-tab.default-keybinds-list.defaults-section-title">
                        {section_label(section)}
                    </div>
                    <div className={styles::defaultsSectionRows} data-flx="user.keybinds-tab.default-keybinds-list.defaults-section-rows">
                        {rows.collect::<Vec<_>>()}
                    </div>
                </div>
            }
        })
    });
    jsx! {
        <div className={styles::defaultsList} data-flx="user.keybinds-tab.default-keybinds-list.defaults-list--2">{sections.collect::<Vec<_>>()}</div>
    }
}
