// SPDX-License-Identifier: AGPL-3.0-or-later

//! The only door to the markdown parser: `MarkdownParserWasm.ts`, for texts in UTF-16.

pub use markdown_ast::{child_nodes, EmojiKind, Lru, MentionKind, Node, ParserFlags};

use crate::core::wide::Wide;

/// `parseMarkdownAstWithWasm`.
pub fn parse(source: &Wide, flags: u32) -> Vec<Node> {
    markdown_ast::parse(&source.text(), flags)
}

/// `parseMarkdownAstWithSpans`: a half pair becomes one U+FFFD, so the places stay right.
pub fn parse_with_spans(source: &Wide, flags: u32) -> Vec<Node> {
    markdown_ast::parse_with_spans(&source.text(), flags)
}

/// `parseSingleToken`.
pub fn parse_single_token(source: &Wide, flags: u32) -> Option<Node> {
    markdown_ast::parse_single_token(&source.text(), flags)
}

/// Whether two trees show the same, which is what comparing their JSON finds in the source:
/// a link's own text and address as they were written are not part of that JSON.
pub fn shows_same(left: &[Node], right: &[Node]) -> bool {
    left.len() == right.len() && left.iter().zip(right).all(|(left, right)| node_shows_same(left, right))
}

fn node_shows_same(left: &Node, right: &Node) -> bool {
    match (left, right) {
        (
            Node::Link { text, url, escaped, .. },
            Node::Link { text: other_text, url: other_url, escaped: other_escaped, .. },
        ) => {
            url == other_url
                && escaped == other_escaped
                && shows_same(
                    text.as_deref().map_or(&[], std::slice::from_ref),
                    other_text.as_deref().map_or(&[], std::slice::from_ref),
                )
        }
        (Node::List { ordered, items }, Node::List { ordered: other_ordered, items: other_items }) => {
            ordered == other_ordered
                && items.len() == other_items.len()
                && items
                    .iter()
                    .zip(other_items)
                    .all(|(item, other)| item.ordinal == other.ordinal && shows_same(&item.children, &other.children))
        }
        (
            Node::Table { header, alignments, rows },
            Node::Table { header: other_header, alignments: other_alignments, rows: other_rows },
        ) => alignments == other_alignments && node_shows_same(header, other_header) && shows_same(rows, other_rows),
        _ => match (left.children(), right.children()) {
            (Some(children), Some(others)) => {
                let same_shell = match (left, right) {
                    (Node::Blockquote { blank_lines, .. }, Node::Blockquote { blank_lines: other, .. }) => {
                        blank_lines == other
                    }
                    (Node::Spoiler { is_block, .. }, Node::Spoiler { is_block: other, .. }) => is_block == other,
                    (Node::Heading { level, .. }, Node::Heading { level: other, .. }) => level == other,
                    (Node::Alert { alert_type, .. }, Node::Alert { alert_type: other, .. }) => alert_type == other,
                    _ => left.tag_name() == right.tag_name(),
                };
                same_shell && shows_same(children, others)
            }
            // Without children a node is its own fields; these trees carry no places.
            _ => left == right,
        },
    }
}
