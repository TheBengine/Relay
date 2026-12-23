// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/utils/SettingsModalLayoutUtils.ts

//! The keys of the menu in a settings window: a tree of tabs, one of which shows its parts.

use crate::tabs::tab_keyboard_navigation::{get_next_tab_index, get_tab_navigation_direction, TabListOrientation};
use view::prelude::*;
use web::{Element, FocusOptions, HtmlInputElement, ScrollIntoViewOptions, ScrollLogicalPosition};

/// The tab whose parts show. `None`: this menu has no such tabs.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct SettingsTreeApi(pub Option<State<Option<Str>>>);

impl SettingsTreeApi {
    pub fn is_expanded(self, tab: &str) -> bool {
        self.0.is_some_and(|expanded| expanded.with(|expanded| expanded.as_deref() == Some(tab)))
    }
    pub fn expand(self, tab: &str) {
        self.set(Some(tab.to_string().into()));
    }
    pub fn collapse(self, tab: &str) {
        if rx::untracked(|| self.is_expanded(tab)) {
            self.set(None);
        }
    }
    pub fn toggle(self, tab: &str) {
        let expanded = rx::untracked(|| self.is_expanded(tab));
        self.set((!expanded).then(|| tab.to_string().into()));
    }
    fn set(self, tab: Option<Str>) {
        if let Some(expanded) = self.0 {
            expanded.set(tab);
        }
    }
}

const SIDEBAR_LIST_SELECTOR: &str = "[data-settings-sidebar-list]";
const SIDEBAR_ITEM_SELECTOR: &str = "[data-settings-sidebar-item=\"true\"]";

fn is(element: &HtmlElement, attribute: &str) -> bool {
    element.get_attribute(attribute).as_deref() == Some("true")
}
fn is_section_item(element: &HtmlElement) -> bool {
    element.has_attribute("data-section-id")
}
fn is_usable(element: &HtmlElement) -> bool {
    if is(element, "aria-disabled") || element.has_attribute("disabled") || element.hidden() {
        return false;
    }
    if element.closest("[hidden], [aria-hidden=\"true\"], [inert]").ok().flatten().is_some() {
        return false;
    }
    let style = dom::window().get_computed_style(element).ok().flatten();
    let value = |name| style.as_ref().and_then(|style| style.get_property_value(name).ok()).unwrap_or_default();
    value("display") != "none" && value("visibility") != "hidden"
}
fn sidebar_items(list: &HtmlElement) -> Vec<HtmlElement> {
    let Ok(found) = list.query_selector_all(SIDEBAR_ITEM_SELECTOR) else { return Vec::new() };
    (0..found.length()).filter_map(|at| found.get(at)?.dyn_into().ok()).filter(is_usable).collect()
}
fn item_of(list: &HtmlElement, element: Option<Element>) -> Option<HtmlElement> {
    let item: HtmlElement = element?.closest(SIDEBAR_ITEM_SELECTOR).ok()??.dyn_into().ok()?;
    (list.contains(Some(&item)) && is_usable(&item)).then_some(item)
}
fn selected_tab(list: &HtmlElement) -> Option<HtmlElement> {
    let found = list.query_selector("[data-settings-tab=\"true\"][data-selected=\"true\"]").ok()??;
    found.dyn_into().ok()
}
fn active_element() -> Option<Element> {
    dom::document().active_element()
}

/// Tab reaches one item of the menu: the one with the focus, the open one, or the first.
pub fn sync_sidebar_tab_stops(list: Option<&HtmlElement>, preferred: Option<&HtmlElement>) {
    let Some(list) = list else { return };
    let items = sidebar_items(list);
    let target = preferred
        .filter(|preferred| items.contains(preferred))
        .cloned()
        .or_else(|| item_of(list, active_element()))
        .or_else(|| selected_tab(list))
        .or_else(|| items.first().cloned());
    let Some(target) = target else { return };
    for item in items {
        item.set_tab_index(if item == target { 0 } else { -1 });
    }
}

fn move_focus_to_item(list: &HtmlElement, target: &HtmlElement) {
    sync_sidebar_tab_stops(Some(list), Some(target));
    let how = FocusOptions::new();
    how.set_prevent_scroll(true);
    let _ = target.focus_with_options(&how);
    let nearest = ScrollIntoViewOptions::new();
    nearest.set_block(ScrollLogicalPosition::Nearest);
    nearest.set_inline(ScrollLogicalPosition::Nearest);
    target.scroll_into_view_with_scroll_into_view_options(&nearest);
}

fn move_focus_to_tab_and_select(list: &HtmlElement, target: &HtmlElement) {
    move_focus_to_item(list, target);
    let selects = target.get_attribute("data-auto-select-on-keyboard-navigation").as_deref() != Some("false");
    if is(target, "data-settings-tab") && !is(target, "data-selected") && selects {
        target.click();
    }
}

fn is_text_input(element: &Element) -> bool {
    if element.dyn_ref::<HtmlElement>().is_some_and(HtmlElement::is_content_editable) || element.tag_name() == "TEXTAREA" {
        return true;
    }
    let input = element.dyn_ref::<HtmlInputElement>();
    input.is_some_and(|input| matches!(input.type_().as_str(), "" | "text" | "search" | "url" | "email" | "tel"))
}

/// `handleSettingsTreeKeyDown`, on the list itself. `true`: it was one of the menu's keys.
pub fn handle_settings_tree_key_down(event: &KeyboardEvent, tree: SettingsTreeApi) -> bool {
    if event.alt_key() || event.ctrl_key() || event.meta_key() || event.shift_key() {
        return false;
    }
    let target = event.target_element();
    if target.as_ref().is_some_and(is_text_input) {
        return false;
    }
    let Some(list) = event.current_target().closest(SIDEBAR_LIST_SELECTOR).ok().flatten() else { return false };
    let Ok(list) = list.dyn_into::<HtmlElement>() else { return false };
    let items = sidebar_items(&list);
    let current = item_of(&list, target)
        .or_else(|| item_of(&list, active_element()))
        .or_else(|| selected_tab(&list))
        .or_else(|| items.first().cloned());
    let Some(current) = current else { return false };
    let Some(index) = items.iter().position(|item| *item == current) else { return false };
    let taken = || {
        event.prevent_default();
        event.stop_propagation();
        true
    };
    let is_expandable = is(&current, "data-expandable");
    let is_expanded = is(&current, "aria-expanded");
    let tab = current.get_attribute("data-tab-id");
    match event.key().as_str() {
        "ArrowRight" if !is_expandable => false,
        "ArrowRight" if is_expanded => match items.get(index + 1).filter(|next| is_section_item(next)) {
            Some(child) => {
                move_focus_to_item(&list, child);
                taken()
            }
            None => false,
        },
        "ArrowRight" => tab.is_some_and(|tab| {
            tree.expand(&tab);
            taken()
        }),
        "ArrowLeft" if is_section_item(&current) => {
            match items.iter().take(index).rev().find(|item| !is_section_item(item)) {
                Some(parent) => {
                    move_focus_to_item(&list, parent);
                    taken()
                }
                None => false,
            }
        }
        "ArrowLeft" if !is_expandable || !is_expanded => false,
        "ArrowLeft" => tab.is_some_and(|tab| {
            tree.collapse(&tab);
            taken()
        }),
        key => {
            let direction = get_tab_navigation_direction(key, TabListOrientation::Vertical);
            let next = direction.and_then(|direction| get_next_tab_index(Some(index), items.len(), direction));
            match next.and_then(|next| items.get(next)) {
                Some(target) => {
                    move_focus_to_tab_and_select(&list, target);
                    taken()
                }
                None => false,
            }
        }
    }
}
