// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/utils/EditableElement.ts

pub use ui_base::utils::editable_element::CHANNEL_TEXTAREA_SELECTOR;
use ui_base::utils::editable_element::is_editable_element;
use view::web::{Element, EventTarget, HtmlElement, HtmlInputElement, HtmlTextAreaElement};
use wasm_bindgen::JsCast;

/// `isEditableElement`: the element, if text is written in it.
pub fn editable_element(target: Option<&EventTarget>) -> Option<HtmlElement> {
    target?.dyn_ref::<HtmlElement>().filter(|element| is_editable_element(element)).cloned()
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
