// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/ComposerCommandNode.ts

use crate::composer::command_option::CommandOption;
use crate::core::node::{Class, Key};
use crate::core::wide::Wide;
use css::LexicalMessageComposer as styles;
use std::rc::Rc;

#[derive(Debug)]
pub struct ComposerCommandNode {
    pub optional_options: Rc<[CommandOption]>,
}
impl Class for ComposerCommandNode {
    fn kind(&self) -> &'static str {
        "composer-command"
    }
    drawn_as_text!(styles::command);
    closed_at_edges!();
}

pub fn create_composer_command_node(text: Wide, optional_options: Rc<[CommandOption]>) -> Key {
    Key::create_text(ComposerCommandNode { optional_options }, text)
}
pub fn is_composer_command_node(node: Key) -> bool {
    node.is::<ComposerCommandNode>()
}
