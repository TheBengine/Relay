// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerEnter.ts

use super::code_block_indent::is_offset_inside_code_block;
use super::composer_ime::is_primary_modifier_pressed;
use super::composer_offsets::{get_composer_scan_text, get_composer_selection_range};
use super::composer_typeahead_modifier_guard::ComposerTypeaheadActiveState;
use super::slash_slots::focus_first_invalid_slash_slot;
use crate::core::commands::*;
use crate::core::editor::Editor;

pub struct ComposerEnterOptions {
    pub typeahead_active: ComposerTypeaheadActiveState,
    pub submit_on_enter: Box<dyn Fn() -> bool>,
    /// Nothing: the composer has nowhere to send to.
    pub on_enter: Box<dyn Fn() -> Option<view::Callback>>,
}

fn is_selection_in_code_block() -> bool {
    get_composer_selection_range()
        .is_some_and(|range| is_offset_inside_code_block(&get_composer_scan_text(), range.start))
}

pub fn register_composer_enter(editor: &Editor, options: ComposerEnterOptions) -> Off {
    editor.on_command(KEY_ENTER, Priority::High, move |event| {
        let Some(event) = event.as_ref().filter(|_| !(options.typeahead_active)()) else { return false };
        let Some(on_enter) = (options.on_enter)() else { return false };
        let with_modifier = is_primary_modifier_pressed(event);
        let sends = if (options.submit_on_enter)() {
            !event.shift_key() && (with_modifier || !is_selection_in_code_block())
        } else {
            with_modifier
        };
        if !sends {
            return false;
        }
        event.prevent_default();
        if !focus_first_invalid_slash_slot() {
            on_enter.run();
        }
        true
    })
}
