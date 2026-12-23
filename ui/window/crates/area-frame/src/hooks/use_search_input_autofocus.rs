// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useSearchInputAutofocus.ts
// and fluxer_app/src/features/platform/utils/IsTextInputKeyEvent.ts

use super::use_native_platform::{guess_platform, NativePlatform};
use crate::awaiting::user_area::{has_modal_open, quick_switcher_open};
use view::prelude::*;

const MODAL_KEYBOARD_SELECTOR: &str = "[role=\"dialog\"], .modal-backdrop";

fn is_text_entry_element(element: &web::Element) -> bool {
    element.is_instance_of::<web::HtmlInputElement>()
        || element.is_instance_of::<web::HtmlTextAreaElement>()
        || element.dyn_ref::<HtmlElement>().is_some_and(HtmlElement::is_content_editable)
}

fn types_text(key: &str, ctrl_or_meta: bool, alt: bool) -> bool {
    if key.is_empty() || key == "Unidentified" || ctrl_or_meta {
        return false;
    }
    if key == "Dead" {
        return true;
    }
    // `Enter`, `F5`; a single letter is text.
    let is_named = key.len() > 1 && key.starts_with(|c: char| c.is_ascii_uppercase()) && key.bytes().all(|b| b.is_ascii_alphanumeric());
    !(alt || is_named || key.starts_with(char::is_control))
}
pub fn is_text_input_key_event(event: &web::KeyboardEvent) -> bool {
    let alt = event.alt_key() && guess_platform() != NativePlatform::MacOs;
    types_text(&event.key(), event.ctrl_key() || event.meta_key(), alt)
}

fn focus_without_scroll(input: Ref<Option<HtmlElement>>) {
    if let Some(input) = input.get() {
        let options = web::FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = input.focus_with_options(&options);
    }
}

pub fn use_search_input_autofocus(input: Ref<Option<HtmlElement>>) {
    use_effect((), move || {
        let blocked_by_modal = move || {
            let inside = |input: HtmlElement| input.closest(MODAL_KEYBOARD_SELECTOR).is_ok_and(|found| found.is_some());
            untracked(has_modal_open) && !input.get().is_some_and(inside)
        };
        if !blocked_by_modal() {
            focus_without_scroll(input);
        }
        Listener::new(&dom::document(), "keydown", move |event: web::KeyboardEvent| {
            let in_text_entry = dom::document().active_element().is_some_and(|active| is_text_entry_element(&active));
            if !untracked(quick_switcher_open) && !blocked_by_modal() && !in_text_entry && is_text_input_key_event(&event) {
                focus_without_scroll(input);
            }
        })
    });
}

#[cfg(test)]
mod tests {
    use super::types_text;

    #[test]
    fn text_keys() {
        for key in ["a", "A", "ø", "5", " ", "Dead", "👍"] {
            assert!(types_text(key, false, false), "{key}");
        }
        for key in ["", "Unidentified", "Enter", "F5", "\u{7f}"] {
            assert!(!types_text(key, false, false), "{key}");
        }
        assert!(!types_text("a", true, false) && !types_text("a", false, true));
    }
}
