// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/SlashSeparatorNode.tsx

use crate::core::node::{Body, Class, Key, NodeData, Shape};
use crate::core::wide::Wide;
use css::LexicalMessageComposer as styles;
use view::prelude::*;

#[derive(Debug)]
pub struct SlashSeparatorNode;
impl Class for SlashSeparatorNode {
    fn kind(&self) -> &'static str {
        "slash-separator"
    }
    fn shape(&self) -> Shape {
        Shape::Decorator
    }
    fn text_content(&self) -> Option<Wide> {
        Some(" ".into())
    }
    fn create_dom(&self, _node: &NodeData) -> HtmlElement {
        super::host("", "data-lexical-composer-slot-separator", "true")
    }
    fn decorate(&self) -> Option<Node> {
        Some(jsx! {
            <span className={styles::slashSlotSeparator} aria-hidden="true"
                data-flx="lexical.composer.nodes.slash-separator-node.slash-slot-separator">{" "}</span>
        })
    }
}

pub fn create_slash_separator_node() -> Key {
    Key::create(SlashSeparatorNode, Body::Leaf)
}
pub fn is_slash_separator_node(node: Key) -> bool {
    node.is::<SlashSeparatorNode>()
}
