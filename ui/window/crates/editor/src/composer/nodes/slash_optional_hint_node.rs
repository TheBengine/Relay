// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/SlashOptionalHintNode.tsx and SlashOptionalHintPill.tsx

use crate::core::node::{Body, Class, Key, NodeData, Shape};
use crate::core::wide::Wide;
use css::LexicalMessageComposer as styles;
use view::prelude::*;

#[derive(Clone, Debug)]
pub struct SlashOptionalHintNode {
    pub remaining: usize,
}
impl Class for SlashOptionalHintNode {
    fn kind(&self) -> &'static str {
        "slash-optional-hint"
    }
    fn shape(&self) -> Shape {
        Shape::Decorator
    }
    fn text_content(&self) -> Option<Wide> {
        Some(Wide::default())
    }
    fn create_dom(&self, _node: &NodeData) -> HtmlElement {
        super::host("", "data-lexical-composer-optional-hint", "true")
    }
    fn decorate(&self) -> Option<Node> {
        Some(jsx! {
            <span className={styles::optionalHint} aria-hidden="true"
                data-flx="lexical.composer.nodes.slash-optional-hint-pill.optional-hint">
                <flx-i18n data-flx="i18n.translation-safe-message.wrap-text-segments.flx-i18n">
                    {format!("+{} more", self.remaining)}
                </flx-i18n>
            </span>
        })
    }
}

pub fn create_slash_optional_hint_node(remaining: usize) -> Key {
    Key::create(SlashOptionalHintNode { remaining }, Body::Leaf)
}
pub fn is_slash_optional_hint_node(node: Key) -> bool {
    node.is::<SlashOptionalHintNode>()
}
