// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/segmented_tabs/SegmentedTabs.tsx

use crate::accessibility::accessibility;
use crate::motion::{self, Transition};
use crate::tabs::tab_keyboard_navigation::{
    focus_tab, get_next_tab_index, get_tab_navigation_direction, TabListOrientation,
};
use css::SegmentedTabs as styles;
use view::prelude::*;

#[derive(Clone, PartialEq, Default)]
pub struct SegmentedTab {
    pub id: Str,
    pub label: Str,
    pub icon: Node,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Semantics {
    #[default]
    Tabs,
    Radio,
}

#[component]
pub fn SegmentedTabs(
    tabs: Vec<SegmentedTab>,
    selected_tab: Str,
    on_tab_change: Callback<Str>,
    aria_label: Option<Str>,
    class_name: Option<Str>,
    #[default(Semantics::Tabs)] semantics: Semantics,
) -> Node {
    let radio = semantics == Semantics::Radio;
    let selected_index = tabs.iter().position(|tab| tab.id == selected_tab).map_or(-1, |index| index as i32);
    let shown = tabs.iter().cloned().enumerate().map(|(index, tab)| {
        let is_selected = tab.id == selected_tab;
        let on_key_down = with!((tabs, on_tab_change) move |e: KeyboardEvent| {
            let Some(direction) = get_tab_navigation_direction(&e.key(), TabListOrientation::Horizontal) else { return };
            let Some(next) = get_next_tab_index(Some(index), tabs.len(), direction) else { return };
            e.prevent_default();
            e.stop_propagation();
            let Some(tab) = tabs.get(next) else { return };
            on_tab_change.call(tab.id.clone());
            focus_tab(&e, next);
        });
        jsx! {
            <button
                key={&tab.id}
                type="button"
                role={if radio { "radio" } else { "tab" }}
                aria-checked={radio.then_some(is_selected)}
                aria-selected={(!radio).then_some(is_selected)}
                tabIndex={if is_selected { 0 } else { -1 }}
                onClick={with!((on_tab_change, tab) move || on_tab_change.call(tab.id.clone()))}
                onKeyDown={on_key_down}
                className={cx![styles::tab, if is_selected { styles::tabActive } else { styles::tabInactive }]}
                data-flx="ui.segmented-tabs.segmented-tabs.tab.button"
            >
                {if tab.icon.is_empty() {
                    Node::Text(tab.label.clone())
                } else {
                    jsx! {
                        <span className={styles::tabContent} data-flx="ui.segmented-tabs.segmented-tabs.tab.content">
                            {&tab.icon}
                            {&tab.label}
                        </span>
                    }
                }}
            </button>
        }
    });
    let transition =
        if accessibility().use_reduced_motion() { Transition::none() } else { Transition::spring(500.0, 35.0) };
    let count = tabs.len();
    jsx! {
        <div className={cx![styles::container, class_name]} data-flx="ui.segmented-tabs.segmented-tabs.container">
            <div
                className={styles::tabList}
                role={if radio { "radiogroup" } else { "tablist" }}
                aria-label={aria_label}
                aria-orientation={(!radio).then_some("horizontal")}
                data-flx="ui.segmented-tabs.segmented-tabs.tab-list"
            >
                {shown.collect::<Vec<_>>()}
                <motion::Div
                    className={styles::tabBackground}
                    layout={true}
                    transition={transition}
                    style={style! {
                        "width" => format!("calc((100% - 6px) / {count})"),
                        "inset-inline-start" => format!("calc(3px + (100% - 6px) * {selected_index} / {count})"),
                    }}
                    data-flx="ui.segmented-tabs.segmented-tabs.tab-background"
                />
            </div>
        </div>
    }
}
