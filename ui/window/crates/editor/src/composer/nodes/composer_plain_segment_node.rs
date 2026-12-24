// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/ComposerPlainSegmentNode.ts

use crate::composer::textarea_segment_manager::MentionSegmentType;
use crate::core::node::{Class, Key};
use crate::core::wide::Wide;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct ComposerPlainSegmentNode {
    pub segment_type: MentionSegmentType,
    pub segment_id: Rc<str>,
    pub display: Wide,
    pub wire: Wide,
}
impl Class for ComposerPlainSegmentNode {
    fn kind(&self) -> &'static str {
        "composer-plain-segment"
    }
    drawn_as_text!("");
    closed_at_edges!();
}

pub fn create_composer_plain_segment_node(
    segment_type: MentionSegmentType,
    segment_id: Rc<str>,
    display: Wide,
    wire: Wide,
) -> Key {
    let text = display.clone();
    Key::create_text(ComposerPlainSegmentNode { segment_type, segment_id, display, wire }, text)
}
pub fn plain_segment(node: Key) -> Option<ComposerPlainSegmentNode> {
    node.with(ComposerPlainSegmentNode::clone)
}
