// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerCodeIndent.ts

use super::code_block_indent::analyze_code_indent;
use super::composer_offsets::{
    capture_selection_offsets, get_composer_scan_text, replace_composer_text, select_composer_range,
};
use super::composer_typeahead_modifier_guard::ComposerTypeaheadActiveState;
use crate::core::commands::*;
use crate::core::editor::Editor;

/// Tab moves lines of a code block.
pub fn register_composer_code_indent(editor: &Editor, active: &ComposerTypeaheadActiveState) -> Off {
    let active = active.clone();
    editor.on_command(KEY_TAB, Priority::High, move |event| {
        let Some(offsets) = capture_selection_offsets().filter(|_| !active()) else { return false };
        let range = offsets.range();
        let plan = analyze_code_indent(&get_composer_scan_text(), range.start, range.end, event.shift_key());
        let Some(mut plan) = plan else { return false };
        event.prevent_default();
        plan.edits.sort_by_key(|edit| -edit.start);
        for edit in plan.edits {
            replace_composer_text(edit.start, edit.end, edit.text);
        }
        if offsets.anchor > offsets.focus {
            select_composer_range(plan.selection_end, plan.selection_start);
        } else {
            select_composer_range(plan.selection_start, plan.selection_end);
        }
        true
    })
}
