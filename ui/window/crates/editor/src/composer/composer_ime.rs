// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerIME.ts and ../../messaging/utils/IMECompositionUtils.ts

use crate::core::commands::*;
use crate::core::editor::Editor;
use web_sys::KeyboardEvent;

/// The key belongs to an input method that is writing.
pub fn is_ime_composing(event: &KeyboardEvent) -> bool {
    event.is_composing() || event.key_code() == 229
}

/// `isPrimaryModifierPressed` of PlatformHelpers.ts
pub(super) fn is_primary_modifier_pressed(event: &KeyboardEvent) -> bool {
    event.ctrl_key() && !event.meta_key()
}

pub fn register_composer_ime_command_guard(editor: &Editor) -> Off {
    let keys = [KEY_ARROW_UP, KEY_ARROW_DOWN, KEY_ESCAPE, KEY_TAB];
    let enter = editor.on_command(KEY_ENTER, Priority::Critical, |event| event.as_ref().is_some_and(is_ime_composing));
    let keys = keys.map(|key| editor.on_command(key, Priority::Critical, is_ime_composing));
    off_all(std::iter::once(enter).chain(keys))
}
