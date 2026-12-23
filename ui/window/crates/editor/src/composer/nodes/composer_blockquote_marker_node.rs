// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/ComposerBlockquoteMarkerNode.ts

use crate::core::node::{Class, Key};
use crate::core::wide::Wide;
use css::LexicalMessageComposer as styles;

#[derive(Debug)]
pub struct ComposerBlockquoteMarkerNode;
impl Class for ComposerBlockquoteMarkerNode {
    fn kind(&self) -> &'static str {
        "composer-blockquote-marker"
    }
    drawn_as_text!(&[styles::marker, styles::blockquoteMarker].join(" "));
    closed_at_edges!();
}

pub fn create_composer_blockquote_marker_node(text: Wide) -> Key {
    Key::create_text(ComposerBlockquoteMarkerNode, text)
}
