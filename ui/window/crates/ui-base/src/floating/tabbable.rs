// SPDX-License-Identifier: AGPL-3.0-or-later
// After the npm package tabbable, with `displayCheck: 'full'`, without shadow roots

use super::elements::{as_html, document_of, is_named, window_of};
use view::prelude::*;
use view::web::{Element, HtmlInputElement, NodeList};

const CANDIDATES: &str = "input,select,textarea,a[href],area[href],button,[tabindex]:not(slot),audio[controls],video[controls],\
    [contenteditable=\"\"],[contenteditable=\"true\" i],[contenteditable=\"plaintext-only\" i],details>summary:first-of-type,details";

pub(crate) fn listed(found: Result<NodeList, JsValue>) -> Vec<Element> {
    let Ok(found) = found else { return Vec::new() };
    (0..found.length()).filter_map(|n| found.item(n)).map(JsCast::unchecked_into).collect()
}

fn is(element: &Element, selector: &str) -> bool {
    element.matches(selector).unwrap_or(false)
}

fn is_hidden(element: &Element) -> bool {
    let css = window_of(element).get_computed_style(element).ok().flatten();
    let visibility = css.and_then(|css| css.get_property_value("visibility").ok()).unwrap_or_default();
    let summary_of = is(element, "details>summary:first-of-type").then(|| element.parent_element()).flatten();
    matches!(visibility.as_str(), "hidden" | "collapse")
        || is(summary_of.as_ref().unwrap_or(element), "details:not([open]) *")
        || !element.is_connected()
        || element.get_client_rects().length() == 0
}

fn is_focusable(element: &Element) -> bool {
    // `:disabled` also knows of the fieldset around it and its first legend.
    !is(element, ":disabled,[inert],[inert] *,input[type=\"hidden\" i]")
        && !(is_named(element, &["details"]) && element.query_selector(":scope > summary").ok().flatten().is_some())
        && !is_hidden(element)
}

fn tab_index(element: &Element) -> i32 {
    let index = as_html(element).map_or_else(|| element.unchecked_ref::<HtmlElement>().tab_index(), HtmlElement::tab_index);
    let has_own = || element.get_attribute("tabindex").is_some_and(|index| crate::utils::js::parse_int(&index).is_some());
    let counts = || is(element, "audio,video,details,[contenteditable=\"\"],[contenteditable=\"true\" i],[contenteditable=\"plaintext-only\" i]");
    if index < 0 && counts() && !has_own() { 0 } else { index }
}

/// Of radio buttons that belong together only the chosen one is reached with Tab.
fn is_other_radio(element: &Element) -> bool {
    if !is(element, "input[type=\"radio\" i]") {
        return false;
    }
    let radio = element.unchecked_ref::<HtmlInputElement>();
    let (name, form) = (radio.name(), radio.form());
    if name.is_empty() {
        return false;
    }
    let all = match &form {
        Some(form) => form.query_selector_all("input[type=\"radio\"]"),
        None => document_of(element).query_selector_all("input[type=\"radio\"]"),
    };
    let chosen = listed(all).into_iter().map(|other| other.unchecked_into::<HtmlInputElement>());
    let chosen = chosen.into_iter().find(|other| other.checked() && other.name() == name && other.form() == form);
    chosen.is_some_and(|chosen| chosen != *radio)
}

fn can_tab(element: &Element) -> bool {
    !is_other_radio(element) && tab_index(element) >= 0 && is_focusable(element)
}

pub(crate) fn is_tabbable(element: &Element) -> bool {
    is(element, CANDIDATES) && can_tab(element)
}

pub(crate) fn focusable(container: &Element) -> Vec<Element> {
    let mut all = listed(container.query_selector_all(CANDIDATES));
    all.retain(is_focusable);
    all
}

/// In the order Tab goes.
pub(crate) fn tabbable(container: &Element) -> Vec<Element> {
    let mut all = listed(container.query_selector_all(CANDIDATES));
    all.retain(can_tab);
    // First those with a positive `tabindex`, by it; the rest as they stand.
    all.sort_by_key(|element| match tab_index(element) {
        0 => i32::MAX,
        index => index,
    });
    all
}

/// Takes everything in `container` out of the tab order until [`enable_focus_inside`].
pub(crate) fn disable_focus_inside(container: &Element) {
    for element in tabbable(container) {
        let _ = element.set_attribute("data-tabindex", &element.get_attribute("tabindex").unwrap_or_default());
        let _ = element.set_attribute("tabindex", "-1");
    }
}
pub(crate) fn enable_focus_inside(container: &Element) {
    for element in listed(container.query_selector_all("[data-tabindex]")) {
        let index = element.get_attribute("data-tabindex").unwrap_or_default();
        let _ = element.remove_attribute("data-tabindex");
        let _ = if index.is_empty() { element.remove_attribute("tabindex") } else { element.set_attribute("tabindex", &index) };
    }
}
