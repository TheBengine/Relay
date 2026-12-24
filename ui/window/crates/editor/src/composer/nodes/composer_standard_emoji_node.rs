// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/ComposerStandardEmojiNode.tsx

use super::composer_atomic_token_node::{ComposerAtomicPresentation, Token};
use super::pills::{ComposerStandardEmoji, StandardEmojiPill};
use crate::core::node::{Body, Class, Key, NodeData, Shape};
use crate::core::wide::Wide;
use css::ComposerInline as inline;
use css::LexicalMessageComposer as styles;
use std::rc::Rc;
use view::prelude::*;

#[derive(Clone, Debug)]
pub struct ComposerStandardEmojiNode {
    pub token: Token,
    pub name: Rc<str>,
    pub surrogate: Wide,
    pub url: Option<Rc<str>>,
}
impl ComposerStandardEmojiNode {
    pub fn wire(&self) -> Wide {
        if self.token.literal { self.token.display.clone() } else { self.surrogate.clone() }
    }
}
impl Class for ComposerStandardEmojiNode {
    fn kind(&self) -> &'static str {
        "composer-standard-emoji"
    }
    fn shape(&self) -> Shape {
        Shape::Decorator
    }
    fn text_content(&self) -> Option<Wide> {
        Some(self.token.display.clone())
    }
    fn create_dom(&self, _node: &NodeData) -> HtmlElement {
        super::host(styles::emojiHost, "data-lexical-composer-standard-emoji", &self.name)
    }
    fn decorate(&self) -> Option<Node> {
        let display = Str::from(self.token.display.text());
        let content = if self.token.literal {
            jsx! {
                <span className={inline::literal}
                    data-flx="lexical.composer.nodes.composer-standard-emoji-node.literal">{display}</span>
            }
        } else {
            let pill = StandardEmojiPill { surrogate: self.surrogate.text().into(), url: self.url.clone(), display };
            jsx! { <ComposerStandardEmoji pill={pill} /> }
        };
        Some(jsx! {
            <ComposerAtomicPresentation spoiler={self.token.spoiler}>{content}</ComposerAtomicPresentation>
        })
    }
}

pub fn create_composer_standard_emoji_node(
    name: Rc<str>,
    surrogate: Wide,
    url: Option<Rc<str>>,
    display: Wide,
) -> Key {
    Key::create(ComposerStandardEmojiNode { token: Token::new(display), name, surrogate, url }, Body::Leaf)
}
