// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/tabs/Tabs.tsx

use super::tab_keyboard_navigation::{
    focus_tab, get_next_tab_index, get_tab_navigation_direction, TabListOrientation, TabNavigationDirection,
};
use crate::{ScrollAxis, Scroller};
use css::Tabs as styles;
use view::prelude::*;

#[derive(Clone, PartialEq)]
pub struct TabItem {
    pub key: Str,
    pub label: Node,
}

pub fn tab_element_id(id_prefix: &str, key: &str) -> Str {
    format!("{id_prefix}-tab-{key}").into()
}

pub fn tab_panel_element_id(id_prefix: &str, key: &str) -> Str {
    format!("{id_prefix}-panel-{key}").into()
}

fn reading_direction(direction: TabNavigationDirection, element: &web::Element) -> TabNavigationDirection {
    let style = || dom::window().get_computed_style(element).ok().flatten();
    let rtl = || style().and_then(|style| style.get_property_value("direction").ok()).as_deref() == Some("rtl");
    match direction {
        TabNavigationDirection::Previous if rtl() => TabNavigationDirection::Next,
        TabNavigationDirection::Next if rtl() => TabNavigationDirection::Previous,
        direction => direction,
    }
}

#[component]
pub fn Tabs(
    tabs: Vec<TabItem>,
    active_tab: Str,
    on_tab_change: Callback<Str>,
    class_name: Option<Str>,
    id_prefix: Option<Str>,
) -> Node {
    let shown = tabs.iter().cloned().enumerate().map(|(index, TabItem { key, label })| {
        let is_selected = key == active_tab;
        let on_key_down = with!((tabs, on_tab_change) move |e: KeyboardEvent| {
            let Some(direction) = get_tab_navigation_direction(&e.key(), TabListOrientation::Horizontal) else { return };
            let direction = reading_direction(direction, &e.current_target());
            let Some(next) = get_next_tab_index(Some(index), tabs.len(), direction) else { return };
            let Some(tab) = tabs.get(next) else { return };
            e.prevent_default();
            e.stop_propagation();
            on_tab_change.call(tab.key.clone());
            focus_tab(&e, next);
        });
        jsx! {
            <button
                key={&key}
                type="button"
                role="tab"
                id={id_prefix.as_ref().map(|prefix| tab_element_id(prefix, &key))}
                aria-controls={id_prefix.as_ref().map(|prefix| tab_panel_element_id(prefix, &key))}
                aria-selected={is_selected}
                tabIndex={if is_selected { 0 } else { -1 }}
                className={cx![styles::tab, (is_selected, styles::selected)]}
                onClick={with!((on_tab_change, key) move || on_tab_change.call(key.clone()))}
                onKeyDown={on_key_down}
                data-flx="ui.tabs.tab.button"
            >
                {label}
            </button>
        }
    });
    jsx! {
        <Scroller orientation={ScrollAxis::Horizontal} fade key="tabs-horizontal-scroller" data-flx="ui.tabs.scroller">
            <div role="tablist" aria-orientation="horizontal" className={cx![styles::container, class_name]} data-flx="ui.tabs.container">
                {shown.collect::<Vec<_>>()}
            </div>
        </Scroller>
    }
}
