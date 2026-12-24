// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/InputFocusManager.ts, IsTextInputKeyEvent.ts and features/input/TextEntryElementPolicy.ts

use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use view::web::Element;

/// What lies over the window and keeps the focus from what is below. The owners' stores belong to
/// crates above; whoever starts the window says how to ask them.
#[derive(Clone)]
pub struct FocusBlockers {
    /// `Modal.hasModalOpen()`.
    pub has_modal_open: Rc<dyn Fn() -> bool>,
    /// `Popout.getPopouts().length > 0`.
    pub has_popouts_open: Rc<dyn Fn() -> bool>,
    /// `MediaViewer.isOpen`.
    pub is_media_viewer_open: Rc<dyn Fn() -> bool>,
    /// `QuickSwitcher.getIsOpen()`.
    pub is_quick_switcher_open: Rc<dyn Fn() -> bool>,
}

thread_local! {
    static BLOCKERS: RefCell<Option<FocusBlockers>> = const { RefCell::new(None) };
}

pub fn connect_focus_blockers(blockers: FocusBlockers) {
    BLOCKERS.set(Some(blockers));
}

/// False while nothing is connected.
pub(crate) fn is_blocked(by: impl Fn(&FocusBlockers) -> Rc<dyn Fn() -> bool>) -> bool {
    let ask = BLOCKERS.with_borrow(|blockers| blockers.as_ref().map(by));
    ask.is_some_and(|ask| rx::untracked(|| ask()))
}

/// `QuickSwitcher.getIsOpen()`.
pub fn is_quick_switcher_open() -> bool {
    is_blocked(|by| by.is_quick_switcher_open.clone())
}

fn is_field(element: &Element) -> bool {
    matches!(element.tag_name().as_str(), "INPUT" | "TEXTAREA")
}

fn takes_text(element: &Element) -> bool {
    let editable = || element.unchecked_ref::<HtmlElement>().content_editable() == "true";
    is_field(element) || (element.tag_name() == "DIV" && editable())
}

/// Whether the message field may take the focus: nothing is open over it and no other field has it.
pub fn can_focus_textarea(textarea: Option<&HtmlElement>) -> bool {
    if let Some(element) = textarea {
        let disabled = is_field(element) && element.has_attribute("disabled");
        let hidden = || element.closest("[hidden], [inert], [aria-hidden=\"true\"]").ok().flatten().is_some();
        if disabled || element.get_attribute("aria-disabled").as_deref() == Some("true") || hidden() {
            return false;
        }
    }
    let active = dom::document().active_element().filter(takes_text);
    let another_has_it = active.is_some_and(|active| Some(&active) != textarea.map(|element| &**element));
    !(is_blocked(|by| by.has_modal_open.clone())
        || is_blocked(|by| by.is_media_viewer_open.clone())
        || is_blocked(|by| by.has_popouts_open.clone())
        || another_has_it)
}

/// Answers whether it took the focus. `force` asks nobody.
pub fn safe_focus(element: &HtmlElement, force: bool) -> bool {
    if !force && !can_focus_textarea(Some(element)) {
        return false;
    }
    let _ = element.focus();
    true
}

/// `TextEntryElementPolicy.isTextEntry`.
pub fn is_text_entry(element: &Element) -> bool {
    if element.dyn_ref::<HtmlElement>().is_some_and(HtmlElement::is_content_editable) {
        return true;
    }
    match element.tag_name().as_str() {
        "TEXTAREA" => true,
        "INPUT" => {
            let kind = element.unchecked_ref::<web::HtmlInputElement>().type_().to_lowercase();
            matches!(kind.as_str(), "email" | "number" | "password" | "search" | "tel" | "text" | "url")
        }
        _ => element.get_attribute("role").as_deref() == Some("textbox"),
    }
}

/// Whether the key would write something. On a Mac, which Relay does not run on, Alt writes too.
pub fn is_text_input_key_event(event: &web::KeyboardEvent) -> bool {
    let key = event.key();
    if key.is_empty() || key == "Unidentified" || event.ctrl_key() || event.meta_key() {
        return false;
    }
    if key == "Dead" {
        return true;
    }
    let is_name = || {
        key.len() > 1
            && key.starts_with(|c: char| c.is_ascii_uppercase())
            && key.chars().all(|c| c.is_ascii_alphanumeric())
    };
    if event.alt_key() || is_name() {
        return false;
    }
    !key.chars().next().is_some_and(|first| matches!(first as u32, 0..=0x1f | 0x7f..=0x9f))
}
