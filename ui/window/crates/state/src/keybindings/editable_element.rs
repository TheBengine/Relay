// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/utils/EditableElement.ts

use view::web::{Element, EventTarget, HtmlElement, HtmlInputElement, HtmlTextAreaElement};
use wasm_bindgen::JsCast;

pub const CHANNEL_TEXTAREA_SELECTOR: &str = "[data-channel-textarea]";

/// `isEditableElement`: the element, if text is written in it.
pub fn editable_element(target: Option<&EventTarget>) -> Option<HtmlElement> {
    let element = target?.dyn_ref::<HtmlElement>()?;
    let is_editable = element.is_content_editable()
        || element.tag_name() == "TEXTAREA"
        || element.dyn_ref::<HtmlInputElement>().is_some_and(|input| {
            !matches!(
                input.type_().to_lowercase().as_str(),
                "button" | "checkbox" | "radio" | "range" | "color" | "file" | "image" | "submit" | "reset"
            )
        });
    is_editable.then(|| element.clone())
}

pub fn is_channel_textarea_element(target: &Element) -> bool {
    target.matches(CHANNEL_TEXTAREA_SELECTOR).unwrap_or(false)
}

pub fn get_editable_element_value(target: &HtmlElement) -> String {
    if let Some(area) = target.dyn_ref::<HtmlTextAreaElement>() {
        return area.value();
    }
    if let Some(input) = target.dyn_ref::<HtmlInputElement>() {
        return input.value();
    }
    target.text_content().unwrap_or_default()
}
