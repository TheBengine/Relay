// SPDX-License-Identifier: AGPL-3.0-or-later
// From the parts of LexicalChannelTextareaContent.tsx that give the field the focus

use base::Id;
use editor::composer::composer_handle::ComposerHandle;
use state::component_bus::{self as bus, FocusTextarea};
use state::messaging::composer_key::ComposerKey;
use state::threads::active_composer::active_composer;
use ui_base::accessibility::register_jump_section_focus_handler;
use ui_base::state::keyboard_mode;
use view::prelude::*;
use wasm_bindgen::JsCast;

pub struct ComposerFocus {
    pub composer_key: ComposerKey,
    pub handle: Ref<Option<ComposerHandle>>,
    pub container: Ref<Option<HtmlElement>>,
    pub content_area: Ref<Option<HtmlElement>>,
    pub editable: Ref<Option<HtmlElement>>,
    pub is_focused: State<bool>,
    pub input_disabled: bool,
    pub input_suppressed: bool,
    pub editing_message_id: Option<Id>,
}

pub fn use_composer_focus(composer: ComposerFocus) {
    let ComposerFocus {
        composer_key,
        handle,
        container,
        content_area,
        editable,
        is_focused,
        input_disabled,
        input_suppressed,
        editing_message_id,
    } = composer;
    let focus = move || {
        let handle = handle.get();
        if let Some(handle) = &handle {
            handle.focus();
        }
        handle.is_some()
    };
    use_effect(input_disabled, move || {
        let container = container.get().filter(|_| !input_disabled)?;
        Some(register_jump_section_focus_handler(&container, focus))
    });
    // The space around the text belongs to it.
    use_effect((), move || {
        let area = content_area.get()?;
        let on_mouse_down = with!((area) move |event: web_sys::MouseEvent| {
            let editable = area.query_selector("[data-channel-textarea]").ok().flatten();
            let target = event.target().and_then(|target| target.dyn_into::<web_sys::Node>().ok());
            if editable.is_some_and(|editable| target.is_some_and(|target| !editable.contains(Some(&target)))) {
                event.prevent_default();
                focus();
            }
        });
        Some(Listener::new(&area, "mousedown", on_mouse_down))
    });
    use_effect(input_suppressed, move || {
        if input_suppressed {
            if let Some(editable) = editable.get().filter(|editable| dom::document().active_element().as_ref() == Some(editable)) {
                let _ = editable.blur();
            }
            is_focused.set(false);
        }
    });
    use_effect(composer_key.clone(), with!((composer_key) move || active_composer().register(composer_key)));
    let is_editing = editing_message_id.is_some();
    use_effect((composer_key.clone(), is_editing, input_disabled), move || {
        bus::FOCUS_TEXTAREA.subscribe(move |FocusTextarea { channel, enter_keyboard_mode }| {
            let is_meant = channel.map_or_else(|| active_composer().accepts(&composer_key), |id| composer_key == ComposerKey::from(id));
            if is_meant && !input_disabled && !is_editing {
                if enter_keyboard_mode {
                    keyboard_mode().enter(true);
                }
                focus();
            }
        })
    });
    let was_editing = use_ref(|| false);
    use_effect((is_editing, input_disabled), move || {
        if was_editing.get() && !is_editing && !input_disabled {
            focus();
        }
        was_editing.set(is_editing);
    });
}
