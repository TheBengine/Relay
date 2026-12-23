// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerMarkdownShortcuts.ts

use super::composer_ime::is_primary_modifier_pressed;
use super::composer_offsets::{get_composer_content_selection_range, wrap_composer_selection};
use crate::core::commands::*;
use crate::core::editor::Editor;

pub fn register_composer_markdown_shortcuts(editor: &Editor) -> Off {
    editor.on_command(KEY_DOWN, Priority::High, |event| {
        if !is_primary_modifier_pressed(event) || event.alt_key() {
            return false;
        }
        let wrapper = match (event.key().to_lowercase().as_str(), event.shift_key()) {
            ("b", false) => "**",
            ("i", false) => "*",
            ("u", false) => "__",
            ("s", true) => "~~",
            _ => return false,
        };
        if get_composer_content_selection_range().is_none_or(|range| range.start == range.end) {
            return false;
        }
        event.prevent_default();
        wrap_composer_selection(wrapper, wrapper);
        true
    })
}
