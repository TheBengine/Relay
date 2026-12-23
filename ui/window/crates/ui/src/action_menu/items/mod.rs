// SPDX-License-Identifier: AGPL-3.0-or-later

//! `features/ui/action_menu/items`: what several menus share. Those that need stores are with their areas.

pub mod search_provider_menu_items;
pub mod search_provider_menu_utils;
pub mod translate_menu_items;

pub use search_provider_menu_items::SearchProviderContextMenuItems;
pub use search_provider_menu_utils::{
    build_search_provider_sheet_items, get_search_provider_menu_state, SearchProviderMenuEngine, SearchProviderMenuState,
};
pub use translate_menu_items::TranslateMenuItems;
