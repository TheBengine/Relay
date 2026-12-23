// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/useChannelComposerGlobalShortcuts.ts

//! Typing goes into the composer, wherever the focus is.

use base::Id;
use editor::composer::composer_handle::ComposerHandle;
use state::component_bus as bus;
use state::{message_focus, slots};
use ui::state::context_menu::context_menu;
use ui_base::state::keyboard_mode;
use ui_base::utils::input_focus::{can_focus_textarea, is_text_input_key_event, safe_focus};
use view::prelude::*;

/// A menu or the search for channels has the keys.
pub fn is_something_else_open() -> bool {
    slots::QUICK_SWITCHER_IS_OPEN.is_filled() && slots::QUICK_SWITCHER_IS_OPEN.call(()) || context_menu().current().is_some()
}

pub fn is_on_a_message() -> bool {
    keyboard_mode().enabled() && message_focus().focused_message_id().is_some()
}

pub fn use_channel_composer_global_shortcuts(
    channel_id: Id,
    handle: Ref<Option<ComposerHandle>>,
    editable: Ref<Option<HtmlElement>>,
    input_disabled: bool,
    is_focused: bool,
    on_arrow_up_empty: Callback<()>,
) {
    let on_key = use_latest(move |event: web_sys::KeyboardEvent| {
        if input_disabled || is_focused {
            return;
        }
        let Some(element) = editable.get().filter(|element| can_focus_textarea(Some(element))) else { return };
        if rx::untracked(|| is_something_else_open() || is_on_a_message()) || !is_text_input_key_event(&event) {
            return;
        }
        if event.key() == "Dead" {
            safe_focus(&element, true);
            return;
        }
        event.prevent_default();
        safe_focus(&element, true);
        if let Some(handle) = handle.get() {
            handle.focus();
            handle.insert_text_at_cursor(event.key().into());
        }
    });
    let on_arrow_up = use_latest(move |event: web_sys::KeyboardEvent| {
        let has_modifier = event.shift_key() || event.alt_key() || event.ctrl_key() || event.meta_key();
        if input_disabled || is_focused || event.key() != "ArrowUp" || has_modifier {
            return;
        }
        let Some(element) = editable.get().filter(|element| can_focus_textarea(Some(element))) else { return };
        if rx::untracked(|| is_something_else_open() || keyboard_mode().enabled()) {
            return;
        }
        let handle = handle.get();
        if handle.as_ref().is_some_and(|handle| !handle.projection().display.trim().is_empty()) {
            return;
        }
        event.prevent_default();
        safe_focus(&element, true);
        if let Some(handle) = handle {
            handle.focus();
        }
        on_arrow_up_empty.call(());
    });
    let on_escape = use_latest(move |event: web_sys::KeyboardEvent| {
        if event.default_prevented() || event.is_composing() || event.key() != "Escape" || event.shift_key() {
            return;
        }
        event.prevent_default();
        if bus::TEXTAREA_DISMISS_AFFORDANCE.dispatch_to_first_result(channel_id, |closed| *closed).is_some() {
            event.stop_propagation();
        } else {
            bus::ESCAPE_PRESSED.dispatch(channel_id);
        }
    });
    use_effect((), move || {
        let keys = [on_key, on_arrow_up, on_escape];
        let keys = keys.map(|on| Listener::new(&dom::window(), "keydown", move |event: web_sys::KeyboardEvent| on.call(event)));
        move || drop(keys)
    });
}
