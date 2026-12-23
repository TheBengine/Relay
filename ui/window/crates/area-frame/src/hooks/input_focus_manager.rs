// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/InputFocusManager.ts

use crate::awaiting::user_area::{has_modal_open, has_popouts_open, media_viewer_open};
use view::prelude::*;

fn is_focusable_element(element: &web::Element) -> bool {
    element.is_instance_of::<web::HtmlInputElement>()
        || element.is_instance_of::<web::HtmlTextAreaElement>()
        || element.dyn_ref::<web::HtmlDivElement>().is_some_and(|div| div.content_editable() == "true")
}

pub fn is_input_focused(excluding: Option<&HtmlElement>) -> bool {
    let active = dom::document().active_element().filter(is_focusable_element);
    active.is_some_and(|active| excluding.is_none_or(|excluding| *excluding.unchecked_ref::<web::Element>() != active))
}

pub fn can_focus_textarea(textarea: Option<&HtmlElement>) -> bool {
    if let Some(textarea) = textarea {
        let disabled = textarea.dyn_ref::<web::HtmlInputElement>().is_some_and(web::HtmlInputElement::disabled)
            || textarea.dyn_ref::<web::HtmlTextAreaElement>().is_some_and(web::HtmlTextAreaElement::disabled);
        if disabled
            || textarea.get_attribute("aria-disabled").as_deref() == Some("true")
            || textarea.closest("[hidden], [inert], [aria-hidden=\"true\"]").is_ok_and(|found| found.is_some())
        {
            return false;
        }
    }
    let covered = untracked(|| has_modal_open() || media_viewer_open() || has_popouts_open());
    !covered && !is_input_focused(textarea)
}

pub fn safe_focus(element: &HtmlElement, force: bool) -> bool {
    if !force && !can_focus_textarea(Some(element)) {
        return false;
    }
    let _ = element.focus();
    true
}
