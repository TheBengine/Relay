// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/accessibility/utils/FocusableElements.ts

use view::prelude::*;
use view::web::{Element, NodeList};

pub const FOCUSABLE_SELECTOR: &str = "a[href],button:not([disabled]),input:not([disabled]):not([type=\"hidden\"]),\
    select:not([disabled]),textarea:not([disabled]),[contenteditable=\"true\"],[tabindex]";

fn has_rendered_box(element: &Element) -> bool {
    let has_rects = |element: &Element| element.get_client_rects().length() > 0;
    let children = element.children();
    has_rects(element) || (0..children.length()).filter_map(|n| children.item(n)).any(|child| has_rects(&child))
}

pub fn is_hidden_from_user(element: &Element) -> bool {
    matches!(element.closest("[inert], [aria-hidden=\"true\"]"), Ok(Some(_))) || !has_rendered_box(element)
}

pub fn is_focusable(element: &Element) -> bool {
    element.is_instance_of::<HtmlElement>()
        && element.matches(FOCUSABLE_SELECTOR).unwrap_or(false)
        && !is_hidden_from_user(element)
}

pub fn is_tabbable(element: &Element) -> bool {
    is_focusable(element) && element.unchecked_ref::<HtmlElement>().tab_index() >= 0
}

/// Gives it the focus and leaves what is around it where it stands.
pub fn focus_without_scrolling(element: &HtmlElement) {
    let options = view::web::FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = element.focus_with_options(&options);
}

/// `querySelectorAll(FOCUSABLE_SELECTOR)` as a list.
pub(super) fn listed(found: Result<NodeList, JsValue>) -> Vec<HtmlElement> {
    let Ok(found) = found else { return Vec::new() };
    (0..found.length()).filter_map(|n| found.item(n)).map(JsCast::unchecked_into).collect()
}

/// What Tab stops at, in the order of the page.
pub fn tabbable_elements(root: &Element) -> Vec<HtmlElement> {
    tabbable(listed(root.query_selector_all(FOCUSABLE_SELECTOR)))
}

fn tabbable(mut elements: Vec<HtmlElement>) -> Vec<HtmlElement> {
    elements.retain(|element| is_tabbable(element));
    elements
}

/// The nearest thing Tab stops at after (or before) `boundary` and outside of it.
pub fn find_tabbable_outside(boundary: &Element, after: bool) -> Option<HtmlElement> {
    let document = boundary.owner_document()?;
    let place = if after { web::Node::DOCUMENT_POSITION_FOLLOWING } else { web::Node::DOCUMENT_POSITION_PRECEDING };
    let mut outside = tabbable(listed(document.query_selector_all(FOCUSABLE_SELECTOR)))
        .into_iter()
        .filter(|element| !boundary.contains(Some(element)) && boundary.compare_document_position(element) & place != 0);
    if after { outside.next() } else { outside.last() }
}
