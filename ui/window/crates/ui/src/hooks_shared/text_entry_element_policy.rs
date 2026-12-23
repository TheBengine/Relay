// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/TextEntryElementPolicy.ts

use view::prelude::*;

/// Does typing go into this element?
pub fn is_text_entry(element: &HtmlElement) -> bool {
    if element.is_content_editable() {
        return true;
    }
    match element.tag_name().as_str() {
        "TEXTAREA" => true,
        "INPUT" => matches!(
            element.unchecked_ref::<web::HtmlInputElement>().type_().to_lowercase().as_str(),
            "email" | "number" | "password" | "search" | "tel" | "text" | "url"
        ),
        _ => element.get_attribute("role").as_deref() == Some("textbox"),
    }
}
