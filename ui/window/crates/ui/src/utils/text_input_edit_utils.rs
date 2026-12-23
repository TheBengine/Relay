// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/TextInputEditUtils.ts

use base::text::{byte_of_utf16, utf16_len};
use view::prelude::*;
use view::web::{FocusOptions, HtmlDocument, HtmlInputElement, HtmlTextAreaElement, InputEventInit};

/// A text field of one line or several; positions in it are UTF-16.
#[derive(Clone, PartialEq)]
pub enum EditableTextInput {
    Input(HtmlInputElement),
    Textarea(HtmlTextAreaElement),
}

macro_rules! either {
    ($self:expr, $field:ident => $answer:expr) => {
        match $self {
            EditableTextInput::Input($field) => $answer,
            EditableTextInput::Textarea($field) => $answer,
        }
    };
}

impl EditableTextInput {
    pub fn of(element: &web::Element) -> Option<Self> {
        match element.dyn_ref::<HtmlInputElement>() {
            Some(input) => Some(Self::Input(input.clone())),
            None => element.dyn_ref::<HtmlTextAreaElement>().cloned().map(Self::Textarea),
        }
    }
    pub fn element(&self) -> &HtmlElement {
        either!(self, field => field)
    }
    pub fn value(&self) -> String {
        either!(self, field => field.value())
    }
    /// Start and end; `None` for a field that has none, such as one for numbers.
    pub fn selection(&self) -> Option<(u32, u32)> {
        either!(self, field => Some((field.selection_start().ok()??, field.selection_end().ok()??)))
    }
    fn select(&self, start: u32, end: u32) -> bool {
        either!(self, field => field.set_selection_range(start, end).is_ok())
    }
    fn replace(&self, text: &str, start: u32, end: u32) -> bool {
        let after = start + utf16_len(text) as u32;
        either!(self, field => field.set_range_text_with_start_and_end(text, start, end).is_ok()) && self.select(after, after)
    }
}

const DIALOG_PASTE_TARGET_SELECTOR: &str = "[role=\"dialog\"], [aria-modal=\"true\"]";

pub fn is_dialog_paste_target(target: &web::Element) -> bool {
    target.closest(DIALOG_PASTE_TARGET_SELECTOR).ok().flatten().is_some()
}

fn replace_text_range(input: &EditableTextInput, text: &str, start: u32, end: u32) -> bool {
    let (start, end) = (start.min(end), start.max(end));
    let value = input.value();
    let expected = [
        &value[..byte_of_utf16(&value, start as usize)],
        text,
        &value[byte_of_utf16(&value, end as usize)..],
    ]
    .concat();
    let document = dom::document();
    let is_active = || document.active_element().as_ref() == Some(input.element().as_ref());
    if !is_active() {
        let options = FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = input.element().focus_with_options(&options);
    }
    if is_active() && input.select(start, end) {
        // The only way that can be undone with the keyboard.
        let command = if text.is_empty() { "delete" } else { "insertText" };
        let done = document
            .unchecked_ref::<HtmlDocument>()
            .exec_command_with_show_ui_and_value(command, false, text)
            .unwrap_or(false);
        if done && input.value() == expected {
            return true;
        }
    }
    if !input.replace(text, start, end) {
        return false;
    }
    let init = InputEventInit::new();
    init.set_bubbles(true);
    init.set_data((!text.is_empty()).then_some(text));
    init.set_input_type(if text.is_empty() { "deleteContent" } else { "insertText" });
    if let Ok(event) = web::InputEvent::new_with_event_init_dict("input", &init) {
        let _ = input.element().dispatch_event(&event);
    }
    true
}

pub fn replace_selected_text(input: &EditableTextInput, text: &str) -> bool {
    let (start, end) = input.selection().unwrap_or_else(|| {
        let end = utf16_len(&input.value()) as u32;
        (end, end)
    });
    replace_text_range(input, text, start, end)
}
