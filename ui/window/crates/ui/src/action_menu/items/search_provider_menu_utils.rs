// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/SearchProviderMenuUtils.ts

use crate::action_menu::MenuEntry;
use view::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub struct SearchProviderMenuEngine {
    pub id: Str,
    pub name: Str,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct SearchProviderMenuState {
    pub enabled_engines: Vec<SearchProviderMenuEngine>,
    pub default_engine: Option<SearchProviderMenuEngine>,
    pub alternate_engines: Vec<SearchProviderMenuEngine>,
}

/// Without a default there is nothing to choose instead of it.
pub fn get_search_provider_menu_state(
    enabled_engines: Vec<SearchProviderMenuEngine>,
    default_engine: Option<SearchProviderMenuEngine>,
    non_default_enabled_engines: Vec<SearchProviderMenuEngine>,
) -> SearchProviderMenuState {
    let alternate_engines = if default_engine.is_some() { non_default_enabled_engines } else { Vec::new() };
    SearchProviderMenuState { enabled_engines, default_engine, alternate_engines }
}

/// The same as lines of a table.
pub fn build_search_provider_sheet_items(
    state: &SearchProviderMenuState,
    default_label: Str,
    icon: Node,
    on_default_search: Callback,
    on_search_with_engine: Callback<SearchProviderMenuEngine>,
) -> Vec<MenuEntry> {
    if state.enabled_engines.is_empty() {
        return Vec::new();
    }
    if state.alternate_engines.is_empty() {
        return vec![MenuEntry::action(default_label, on_default_search).icon(icon)];
    }
    let engines = state.default_engine.iter().chain(&state.alternate_engines).map(|engine| {
        let engine = engine.clone();
        let search = with!((engine, on_search_with_engine) move || on_search_with_engine.call(engine.clone()));
        MenuEntry::action(engine.name.clone(), search)
    });
    let submenu = MenuEntry::submenu(default_label, engines.collect());
    vec![submenu.icon(icon).on_select(move || on_default_search.run())]
}
