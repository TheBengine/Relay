// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/ComposerBlockquoteLineNode.ts

use crate::core::node::{Class, Key, NodeData, Shape};
use crate::core::selection::RangeSel;
use crate::core::theme;
use css::LexicalMessageComposer as styles;
use web_sys::HtmlElement;

#[derive(Debug)]
pub struct ComposerBlockquoteLineNode;
impl Class for ComposerBlockquoteLineNode {
    fn kind(&self) -> &'static str {
        "composer-blockquote-line"
    }
    fn shape(&self) -> Shape {
        Shape::Element
    }
    fn is_inline(&self) -> bool {
        true
    }
    fn can_be_empty(&self) -> bool {
        false
    }
    fn create_dom(&self, _node: &NodeData) -> HtmlElement {
        let span = theme::element("span");
        span.set_class_name(styles::blockquoteLine);
        span
    }
    fn insert_new_after(&self, node: Key, _selection: &RangeSel) -> Option<Key> {
        let next = create_composer_blockquote_line_node();
        node.insert_after(next);
        Some(next)
    }
}

pub fn create_composer_blockquote_line_node() -> Key {
    Key::create_element(ComposerBlockquoteLineNode)
}
pub fn is_composer_blockquote_line_node(node: Key) -> bool {
    node.is::<ComposerBlockquoteLineNode>()
}

/// The children, with those of quoted lines in place of the lines.
pub fn get_composer_line_nodes(element: Key) -> Vec<Key> {
    let mut nodes = Vec::new();
    for child in element.children() {
        if is_composer_blockquote_line_node(child) {
            nodes.extend(get_composer_line_nodes(child));
        } else {
            nodes.push(child);
        }
    }
    nodes
}
