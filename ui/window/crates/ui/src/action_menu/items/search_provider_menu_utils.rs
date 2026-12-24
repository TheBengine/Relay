// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/SearchProviderMenuUtils.ts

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

