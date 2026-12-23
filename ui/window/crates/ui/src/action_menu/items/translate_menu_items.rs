// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/TranslateMenuItems.tsx

use super::search_provider_menu_utils::{SearchProviderMenuEngine, SearchProviderMenuState};
use super::SearchProviderContextMenuItems;
use crate::action_menu::context_menu_icons::TranslateIcon;
use crate::action_menu::MenuGroup;
use view::prelude::*;

/// The engines come from the `Translation` store; its area says what opening and choosing one does.
#[component]
pub fn TranslateMenuItems(
    selection_text: Str,
    on_close: Callback,
    state: SearchProviderMenuState,
    /// The engine and the text.
    open_with: Callback<(SearchProviderMenuEngine, Str)>,
    /// Without a usual engine: closes the menu and asks which one, for this text.
    pick_engine: Callback<Str>,
) -> Node {
    if selection_text.is_empty() || state.enabled_engines.is_empty() {
        return Node::Empty;
    }
    let translate = Callback::new(with!((selection_text) move |engine| {
        open_with.call((engine, selection_text.clone()));
        on_close.run();
    }));
    let usual = with!((translate, state) move || match &state.default_engine {
        Some(engine) => translate.call(engine.clone()),
        None => pick_engine.call(selection_text.clone()),
    });
    jsx! {
        <MenuGroup>
            <SearchProviderContextMenuItems state={state} defaultLabel={base::tr!("Translate")}
                icon={jsx! { <TranslateIcon size={20} /> }} onDefaultSearch={usual} onSearchWithEngine={translate} />
        </MenuGroup>
    }
}
