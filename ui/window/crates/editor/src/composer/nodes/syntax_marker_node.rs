// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/SyntaxMarkerNode.ts

use super::composer_blockquote_marker_node::ComposerBlockquoteMarkerNode;
use crate::core::node::{Class, Key};
use crate::core::wide::Wide;
use css::LexicalMessageComposer as styles;

#[derive(Debug)]
pub struct SyntaxMarkerNode;
impl Class for SyntaxMarkerNode {
    fn kind(&self) -> &'static str {
        "syntax-marker"
    }
    drawn_as_text!(styles::marker);
}

pub fn create_syntax_marker_node(text: Wide) -> Key {
    Key::create_text(SyntaxMarkerNode, text)
}
/// The marker of a quote is one too.
pub fn is_syntax_marker_node(node: Key) -> bool {
    node.is::<SyntaxMarkerNode>() || node.is::<ComposerBlockquoteMarkerNode>()
}
