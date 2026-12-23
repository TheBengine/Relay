// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerPlainText.ts

//! The field without looks: what was typed stands there as it is.

use super::nodes::composer_plain_segment_node::plain_segment;
use super::slash_slot_persistence::is_slash_slot_state_segment_id;
use crate::core::commands::{off_all, Off};
use crate::core::editor::Editor;
use crate::core::node::Key;

fn drop_look(node: Key) {
    if node.format() != 0 {
        node.set_format(0);
    }
    if !node.style().is_empty() {
        node.set_style("".into());
    }
}

pub fn register_composer_plain_text(editor: &Editor) -> Off {
    let on = |kind: &'static str, transform: fn(Key)| {
        let editor_now = editor.downgrade();
        editor.on_transform(kind, move |node| {
            if editor_now.upgrade().is_some_and(|editor| !editor.is_composing()) {
                transform(node);
            }
        })
    };
    let back_to_text = |node: Key| {
        node.replace(Key::text(node.text_content()), false);
    };
    off_all([
        on("syntax-marker", back_to_text),
        on("composer-plain-segment", |node| {
            let Some(segment) = plain_segment(node) else { return };
            let text = node.text_content();
            if text != segment.display && !is_slash_slot_state_segment_id(&segment.segment_id) {
                node.replace(Key::text(text), false);
            } else {
                drop_look(node);
            }
        }),
        on("text", drop_look),
    ])
}
