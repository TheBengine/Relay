// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/WebSearchMenuItems.tsx, TranslateMenuItems.tsx,
// ReverseImageSearchMenuItems.tsx and SearchMenuData.tsx

use super::search_provider_picker_modal::SearchProviderPickerModal;
use crate::open_external_url;
use base::tr;
use state::search::url_template_providers::{search_providers, SearchProviderMode, UrlTemplateProvider};
use ui::action_menu::context_menu_icons::{SearchIcon, TranslateIcon};
use ui::action_menu::items::search_provider_menu_utils::{
    get_search_provider_menu_state, SearchProviderMenuEngine, SearchProviderMenuState,
};
use ui::action_menu::items::SearchProviderContextMenuItems;
use ui::action_menu::MenuGroup;
use ui::commands::modal_commands;
use view::prelude::*;

fn menu_state(mode: SearchProviderMode) -> SearchProviderMenuState {
    let store = search_providers(mode);
    let engine = |engine: UrlTemplateProvider| SearchProviderMenuEngine { id: engine.id, name: engine.name };
    let engines = |known: Vec<UrlTemplateProvider>| known.into_iter().map(engine).collect();
    get_search_provider_menu_state(
        engines(store.enabled_engines()),
        store.default_engine().map(engine),
        engines(store.non_default_enabled_engines()),
    )
}

fn open_with(mode: SearchProviderMode, engine_id: &str, query: &str) {
    if let Some(url) = search_providers(mode).build_search_url(engine_id, query) {
        open_external_url(&url);
    }
}

/// With a query that is not empty. Without a page of choice the first search asks for one.
fn provider_items(mode: SearchProviderMode, query: Str, label: Str, icon: Node, on_close: Callback) -> Node {
    let state = menu_state(mode);
    if state.enabled_engines.is_empty() {
        return Node::Empty;
    }
    let search = Callback::new(with!((query, on_close) move |engine: SearchProviderMenuEngine| {
        open_with(mode, &engine.id, &query);
        on_close.run();
    }));
    let default_engine = state.default_engine.clone();
    let usual = with!((search) move || {
        if let Some(engine) = &default_engine {
            return search.call(engine.clone());
        }
        on_close.run();
        let on_pick = Callback::new(with!((query) move |engine_id: Str| open_with(mode, &engine_id, &query)));
        modal_commands::push(move || jsx! { <SearchProviderPickerModal mode={mode} onPick={on_pick.clone()} /> });
    });
    jsx! {
        <MenuGroup>
            <SearchProviderContextMenuItems state={state} defaultLabel={label} icon={icon} onDefaultSearch={usual} onSearchWithEngine={search} />
        </MenuGroup>
    }
}

#[component]
pub fn WebSearchMenuItems(selection_text: Str, on_close: Callback) -> Node {
    if selection_text.is_empty() {
        return Node::Empty;
    }
    let icon = jsx! { <SearchIcon size={20} data-flx="ui.action-menu.items.web-search-menu-items.search-icon" /> };
    provider_items(SearchProviderMode::Text, selection_text, tr!("Search the web"), icon, on_close)
}

/// `TranslateMenuItems`
#[component]
pub fn TranslateSelectionMenuItems(selection_text: Str, on_close: Callback) -> Node {
    if selection_text.is_empty() {
        return Node::Empty;
    }
    let icon = jsx! { <TranslateIcon size={20} data-flx="ui.action-menu.items.translate-menu-items.translate-icon" /> };
    provider_items(SearchProviderMode::Translate, selection_text, tr!("Translate"), icon, on_close)
}

/// Nothing for pictures of Relay itself: they come decrypted from the window's own address, which no page can open.
#[component]
pub fn ReverseImageSearchMenuItems(image_url: Option<Str>, on_close: Callback) -> Node {
    let own = dom::window().location().origin().unwrap_or_default();
    let Some(image_url) = image_url.filter(|url| !url.is_empty() && !url.starts_with(&own)) else { return Node::Empty };
    let icon = jsx! { <SearchIcon size={20} data-flx="ui.action-menu.items.reverse-image-search-menu-items.search-icon" /> };
    provider_items(SearchProviderMode::Image, image_url, tr!("Reverse image search"), icon, on_close)
}
