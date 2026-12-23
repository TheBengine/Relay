// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/ComposerCustomEmojiNode.tsx

use super::composer_atomic_token_node::{ComposerAtomicPresentation, Token};
use super::pills::{ComposerCustomEmoji, CustomEmojiPill};
use crate::core::node::{Body, Class, Key, NodeData, Shape};
use crate::core::wide::Wide;
use css::ComposerInline as inline;
use css::LexicalMessageComposer as styles;
use std::rc::Rc;
use view::prelude::*;

#[derive(Clone, Debug)]
pub struct ComposerCustomEmojiNode {
    pub token: Token,
    pub emoji_id: Rc<str>,
    pub animated: bool,
    pub wire: Wide,
}
impl Class for ComposerCustomEmojiNode {
    fn kind(&self) -> &'static str {
        "composer-custom-emoji"
    }
    fn shape(&self) -> Shape {
        Shape::Decorator
    }
    fn text_content(&self) -> Option<Wide> {
        Some(self.token.display.clone())
    }
    fn create_dom(&self, _node: &NodeData) -> HtmlElement {
        super::host(styles::emojiHost, "data-lexical-composer-emoji", &self.emoji_id)
    }
    fn decorate(&self) -> Option<Node> {
        let (emoji_id, animated) = (self.emoji_id.clone(), self.animated);
        let content = if self.token.literal {
            jsx! {
                <span className={inline::literal} data-flx="lexical.composer.nodes.composer-custom-emoji-node.literal">
                    {self.wire.text()}
                </span>
            }
        } else {
            let pill = CustomEmojiPill { emoji_id, animated, display: self.token.display.text().into() };
            jsx! { <ComposerCustomEmoji pill={pill} /> }
        };
        Some(jsx! {
            <ComposerAtomicPresentation spoiler={self.token.spoiler}>{content}</ComposerAtomicPresentation>
        })
    }
}

pub fn create_composer_custom_emoji_node(emoji_id: Rc<str>, animated: bool, display: Wide, wire: Wide) -> Key {
    Key::create(ComposerCustomEmojiNode { token: Token::new(display), emoji_id, animated, wire }, Body::Leaf)
}
