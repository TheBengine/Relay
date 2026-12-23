// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useSearchInputAutofocus.ts and useCursorAtEnd.ts

use crate::utils::input_focus::{is_blocked, is_text_input_key_event};
use view::prelude::*;
use view::web::{Element, Event, HtmlInputElement};

fn is_text_entry_element(element: &Element) -> bool {
    matches!(element.tag_name().as_str(), "INPUT" | "TEXTAREA")
        || element.dyn_ref::<HtmlElement>().is_some_and(HtmlElement::is_content_editable)
}

fn focus(element: Option<Element>) {
    if let Some(element) = element {
        let options = web::FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = element.unchecked_ref::<HtmlElement>().focus_with_options(&options);
    }
}

/// The search field has the focus from the start, and gets it again when somebody just begins to type.
/// Asks [`crate::utils::input_focus::connect_focus_blockers`] what is open.
pub fn use_search_input_autofocus(input: impl Into<ElementRef>) {
    let input = input.into();
    use_effect(input.clone(), move || {
        let in_dialog = |input: &ElementRef| {
            let dialog = input.get().and_then(|input| input.closest("[role=\"dialog\"], .modal-backdrop").ok()?);
            dialog.is_some()
        };
        let is_behind_modal = move |input: &ElementRef| is_blocked(|by| by.has_modal_open.clone()) && !in_dialog(input);
        if !is_behind_modal(&input) {
            focus(input.get());
        }
        Listener::new(&dom::document(), "keydown", move |event: web::KeyboardEvent| {
            if is_blocked(|by| by.is_quick_switcher_open.clone()) || is_behind_modal(&input) {
                return;
            }
            let active = dom::document().active_element();
            if active == input.get() || active.as_ref().is_some_and(is_text_entry_element) {
                return;
            }
            if is_text_input_key_event(&event) {
                focus(input.get());
            }
        })
    });
}

/// `ref={use_cursor_at_end()}`: whenever the field gets the focus, the cursor stands behind its text.
pub fn use_cursor_at_end() -> Callback<Option<Element>> {
    let node = use_ref(|| None::<Element>);
    let focused = use_ref(|| None::<Listener>);
    let frame = use_ref(|| None::<Frame>);
    use_callback((), move |element: Option<Element>| {
        if node.get() == element {
            return;
        }
        focused.set(None);
        frame.set(None);
        node.set(element.clone());
        let Some(element) = element else { return };
        let place = with!((element) move || {
            let element = element.clone();
            frame.set(Some(Frame::next(move |_| {
                if dom::document().active_element().as_ref() == Some(&element) {
                    let length = dom::value(&element).encode_utf16().count() as u32;
                    // A textarea has the same function.
                    let _ = element.unchecked_ref::<HtmlInputElement>().set_selection_range(length, length);
                }
            })));
        });
        focused.set(Some(Listener::new(&element, "focus", with!((place) move |_: Event| place()))));
        place();
    })
}
