// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/ComposerMentionNode.tsx

use super::composer_atomic_token_node::{ComposerAtomicPresentation, Token};
use super::pills::{ComposerMentionPill, MentionPill};
use crate::composer::textarea_segment_manager::MentionSegmentType;
use crate::core::node::{Class, Key, NodeData, Shape};
use crate::core::wide::Wide;
use css::ComposerInline as inline;
use css::{LexicalMessageComposer as styles, Markup as markup};
use std::rc::Rc;
use view::prelude::*;

pub mod presentation {
    pub const NONE: u32 = 0;
    pub const ITALIC: u32 = 1;
    pub const UNDERLINE: u32 = 1 << 1;
    pub const STRIKE: u32 = 1 << 2;
    pub const SUBTEXT: u32 = 1 << 3;
}

#[derive(Clone, Debug)]
pub struct ComposerMentionNode {
    pub token: Token,
    pub mention_type: MentionSegmentType,
    pub mention_id: Rc<str>,
    pub wire: Wide,
    pub presentation: u32,
}
impl Class for ComposerMentionNode {
    fn kind(&self) -> &'static str {
        "composer-mention"
    }
    fn shape(&self) -> Shape {
        Shape::Decorator
    }
    fn text_content(&self) -> Option<Wide> {
        Some(self.token.display.clone())
    }
    fn create_dom(&self, _node: &NodeData) -> HtmlElement {
        let class = [styles::mentionHost, markup::inlineFormat].join(" ");
        super::host(&class, "data-lexical-composer-mention", self.mention_type.as_str())
    }
    fn decorate(&self) -> Option<Node> {
        let pill = MentionPill {
            mention_type: self.mention_type,
            mention_id: self.mention_id.clone(),
            display: self.token.display.text().into(),
        };
        let content = if self.token.literal {
            jsx! {
                <span className={inline::literal} data-flx="lexical.composer.nodes.composer-mention-node.literal">
                    {self.wire.text()}
                </span>
            }
        } else {
            jsx! { <ComposerMentionPill pill={pill} /> }
        };
        Some(jsx! {
            <ComposerAtomicPresentation spoiler={self.token.spoiler}>
                <span style={mention_presentation_style(self.presentation)}
                    data-flx="lexical.composer.nodes.composer-mention-node.span">{content}</span>
            </ComposerAtomicPresentation>
        })
    }
}

fn mention_presentation_style(shown: u32) -> Style {
    let has = |flag: u32| shown & flag != 0;
    let decorations = [(presentation::UNDERLINE, "underline"), (presentation::STRIKE, "line-through")];
    let decorations: Vec<&str> = decorations.into_iter().filter(|(flag, _)| has(*flag)).map(|(_, name)| name).collect();
    let mut style = Style::new();
    if has(presentation::ITALIC) {
        style = style.with("font-style", "italic");
    }
    if !decorations.is_empty() {
        style = style.with("text-decoration-line", decorations.join(" "));
    }
    if has(presentation::SUBTEXT) {
        style = style.with("font-size", "0.85em").with("color", "var(--text-muted,var(--text-secondary))");
    }
    style
}

pub fn create_composer_mention_node(
    mention_type: MentionSegmentType,
    mention_id: Rc<str>,
    display: Wide,
    wire: Wide,
) -> Key {
    let token = Token::new(display);
    let presentation = presentation::NONE;
    Key::create(ComposerMentionNode { token, mention_type, mention_id, wire, presentation }, crate::core::node::Body::Leaf)
}
pub fn is_composer_mention_node(node: Key) -> bool {
    node.is::<ComposerMentionNode>()
}
