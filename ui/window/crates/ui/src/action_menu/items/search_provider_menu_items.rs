// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/SearchProviderMenuItems.tsx

use super::search_provider_menu_utils::{SearchProviderMenuEngine, SearchProviderMenuState};
use crate::action_menu::{MenuGroup, MenuItem, SubMenu};
use view::prelude::*;

/// Search with the usual engine; if there are more, a submenu with all of them.
#[component]
pub fn SearchProviderContextMenuItems(
    state: SearchProviderMenuState,
    default_label: Str,
    icon: Node,
    on_default_search: Callback,
    on_search_with_engine: Callback<SearchProviderMenuEngine>,
) -> Node {
    if state.enabled_engines.is_empty() {
        return Node::Empty;
    }
    if state.alternate_engines.is_empty() {
        return jsx! { <MenuItem icon={icon} onClick={on_default_search}>{default_label}</MenuItem> };
    }
    let render = move || {
        let search = |engine: &SearchProviderMenuEngine| {
            let engine = engine.clone();
            with!((on_search_with_engine) move || on_search_with_engine.call(engine.clone()))
        };
        jsx! {
            <MenuGroup>
                {state.default_engine.as_ref().map(|engine| jsx! {
                    <MenuItem hint={jsx! { <>{base::tr!("Default")}</> }} onClick={search(engine)}>{engine.name.clone()}</MenuItem>
                })}
                {state.alternate_engines.iter().map(|engine| jsx! {
                    <MenuItem key={engine.id.clone()} onClick={search(engine)}>{engine.name.clone()}</MenuItem>
                }).collect::<Vec<_>>()}
            </MenuGroup>
        }
    };
    jsx! { <SubMenu label={default_label} onTriggerSelect={on_default_search} render={render} /> }
}
