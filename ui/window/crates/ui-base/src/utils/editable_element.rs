// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/utils/EditableElement.ts

use view::prelude::*;

/// The message box of a channel carries this attribute.
pub const CHANNEL_TEXTAREA_SELECTOR: &str = "[data-channel-textarea]";
const NON_TEXT_INPUT_TYPES: [&str; 9] =
    ["button", "checkbox", "radio", "range", "color", "file", "image", "submit", "reset"];

/// Whether typing goes into this element.
pub fn is_editable_element(element: &web::Element) -> bool {
    let Some(html) = element.dyn_ref::<HtmlElement>() else { return false };
    html.is_content_editable()
        || element.tag_name() == "TEXTAREA"
        || element.dyn_ref::<web::HtmlInputElement>().is_some_and(|x| !NON_TEXT_INPUT_TYPES.contains(&&*x.type_()))
}

/// Whether typing in this element writes a message.
pub fn is_message_box(element: &web::Element) -> bool {
    is_editable_element(element) && element.matches(CHANNEL_TEXTAREA_SELECTOR).unwrap_or(false)
}
