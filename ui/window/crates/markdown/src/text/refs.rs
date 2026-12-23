// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/markdown/MarkdownRefs.ts

use super::parse_cache::parse_markdown_content;
use markdown_ast::{child_nodes, EmojiKind, MarkdownContext, MentionKind, Node};

#[derive(Clone, Debug, PartialEq)]
pub struct MarkdownLinkRef {
    pub url: String,
    pub escaped: bool,
    pub in_spoiler: bool,
}

/// Every link, emoji and mention of a text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkdownRefs {
    pub links: Vec<MarkdownLinkRef>,
    pub emojis: Vec<EmojiKind>,
    pub mentions: Vec<MentionKind>,
}

impl MarkdownRefs {
    fn collect(&mut self, node: &Node, in_spoiler: bool) {
        match node {
            Node::Link { url, escaped, .. } => {
                self.links.push(MarkdownLinkRef { url: url.clone(), escaped: *escaped, in_spoiler });
            }
            Node::Emoji { kind, .. } => self.emojis.push(kind.clone()),
            Node::Mention { kind, .. } => self.mentions.push(kind.clone()),
            _ => {}
        }
        let in_spoiler = in_spoiler || matches!(node, Node::Spoiler { .. });
        for child in child_nodes(node) {
            self.collect(child, in_spoiler);
        }
    }
}

pub fn parse_message_markdown_refs(content: &str) -> MarkdownRefs {
    let mut refs = MarkdownRefs::default();
    if !content.is_empty() {
        for node in &*parse_markdown_content(content, MarkdownContext::StandardWithJumbo) {
            refs.collect(node, false);
        }
    }
    refs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_them_everywhere() {
        let refs = parse_message_markdown_refs("- <@1> ||https://a.example/|| [**x**](https://b.example/)\n> 👋 <:cat:23>");
        let links: Vec<_> = refs.links.iter().map(|link| (link.url.as_str(), link.in_spoiler)).collect();
        assert_eq!(links, [("https://a.example/", true), ("https://b.example/", false)]);
        assert_eq!((refs.emojis.len(), refs.mentions.len()), (2, 1));
    }
}
