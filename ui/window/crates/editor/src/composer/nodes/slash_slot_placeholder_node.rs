// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/SlashSlotPlaceholderNode.ts

use crate::core::node::{Class, Key, Mode};
use crate::core::wide::Wide;
use css::LexicalMessageComposer as styles;

const PLACEHOLDER_CHAR: &str = "\u{FEFF}";

/// Keeps the caret inside a slot that holds nothing, and counts as nothing.
#[derive(Debug)]
pub struct SlashSlotPlaceholderNode;
impl Class for SlashSlotPlaceholderNode {
    fn kind(&self) -> &'static str {
        "slash-slot-placeholder"
    }
    fn text_content(&self) -> Option<Wide> {
        Some(Wide::default())
    }
    drawn_as_text!(styles::slashSlotPlaceholder);
    closed_at_edges!();
}

pub fn create_slash_slot_placeholder_node() -> Key {
    Key::create_text(SlashSlotPlaceholderNode, PLACEHOLDER_CHAR).set_mode(Mode::Token)
}
pub fn is_slash_slot_placeholder_node(node: Key) -> bool {
    node.is::<SlashSlotPlaceholderNode>()
}
