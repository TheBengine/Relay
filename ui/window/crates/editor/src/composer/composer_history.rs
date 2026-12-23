// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerHistory.ts

use crate::core::commands::CLEAR_HISTORY;
use crate::core::editor::Editor;
use crate::core::node::ROOT;
use crate::core::update::{tag, UpdateOptions};

/// Undo goes back no further than this.
pub fn reset_composer_history(editor: &Editor) {
    editor.dispatch(CLEAR_HISTORY, ());
    editor.update_with(discrete_merge(), || ROOT.mark_dirty());
}

/// At once, and no step of its own to undo.
pub(super) fn discrete_merge() -> UpdateOptions {
    let mut options = UpdateOptions::discrete();
    options.tags.push(tag::HISTORY_MERGE);
    options
}
