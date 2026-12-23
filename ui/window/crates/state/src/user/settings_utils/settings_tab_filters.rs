// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/settings_utils/SettingsTabFilters.ts

use super::settings_constants::GroupedTabs;
use super::settings_search_index::{search_settings, SettingsSearchResult};

/// The tabs with something that answers the query, and what that is.
pub fn filter_settings_tabs_by_query(grouped_tabs: &GroupedTabs, query: &str) -> (GroupedTabs, Vec<SettingsSearchResult>) {
    if query.trim().is_empty() {
        return (grouped_tabs.clone(), Vec::new());
    }
    let all: Vec<_> = grouped_tabs.iter().flat_map(|(_, tabs)| tabs.iter().cloned()).collect();
    let results = search_settings(query, &all);
    let mut filtered = grouped_tabs.clone();
    for (_, tabs) in &mut filtered {
        tabs.retain(|tab| results.iter().any(|result| result.tab.kind == tab.kind));
    }
    filtered.retain(|(_, tabs)| !tabs.is_empty());
    (filtered, results)
}
