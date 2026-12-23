// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerTypeaheadModifierGuard.ts

use crate::core::commands::*;
use crate::core::editor::Editor;
use std::rc::Rc;
use web_sys::KeyboardEvent;

/// Whether a menu of suggestions is open.
pub type ComposerTypeaheadActiveState = Rc<dyn Fn() -> bool>;

pub fn has_modifier(event: &KeyboardEvent) -> bool {
    event.shift_key() || has_modifier_but_shift(event)
}
fn has_modifier_but_shift(event: &KeyboardEvent) -> bool {
    event.alt_key() || event.ctrl_key() || event.meta_key()
}

pub fn register_composer_typeahead_modifier_guard(editor: &Editor, active: &ComposerTypeaheadActiveState) -> Off {
    let guard = |key: Command<KeyboardEvent>| {
        let active = active.clone();
        editor.on_command(key, Priority::High, move |event| active() && has_modifier(event))
    };
    let keys = [guard(KEY_TAB), guard(KEY_ARROW_UP), guard(KEY_ARROW_DOWN)];
    let active = active.clone();
    let enter = editor.on_command(KEY_ENTER, Priority::High, move |event| {
        let event = event.as_ref().filter(|event| !event.shift_key() && has_modifier_but_shift(event));
        active() && event.is_some()
    });
    off_all(keys.into_iter().chain([enter]))
}
