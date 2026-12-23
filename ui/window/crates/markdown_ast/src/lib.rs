// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/markdown/parser/MarkdownParserWasm.ts

//! Message text to a tree, as the window needs it: Fluxer's parser, told which
//! emojis and bare links there are, and its answer tidied up afterwards.

mod clean;
mod emoji_context;
mod flags;
mod flatten;
pub mod js;
mod lru;
mod resolve_link_url;
pub mod web;

pub use emoji_context::set_bare_link_bases;
pub use flags::{flags_for, MarkdownContext};
pub use fluxer_markdown_parser::ast::{
    AlertType, EmojiKind, GuildNavigationType, ListItem, MentionKind, Node, SourceSpan, TableAlignment, TimestampStyle,
};
pub use fluxer_markdown_parser::refs::{ContentRefs, LinkRef};
pub use fluxer_markdown_parser::ParserFlags;
pub use lru::Lru;
pub use resolve_link_url::{is_bare_link, resolve_link_url};

use fluxer_markdown_parser::{EmojiContext, MarkdownParser, SpanUnits};

fn parser(input: &str, flags: u32) -> MarkdownParser {
    MarkdownParser::new(flags, EmojiContext::parse(&emoji_context::build(input)))
}

/// `parseMarkdownAstWithWasm`.
pub fn parse(input: &str, flags: u32) -> Vec<Node> {
    finish(parser(input, flags).parse(input).unwrap_or_default())
}

/// `parseMarkdownAstWithSpans`: nodes say where they stood, counted in UTF-16 units.
pub fn parse_with_spans(input: &str, flags: u32) -> Vec<Node> {
    finish(parser(input, flags).parse_with_spans(input).unwrap_or_default())
}

fn finish(nodes: Vec<Node>) -> Vec<Node> {
    let mut nodes = clean::clean_all(nodes);
    flatten::flatten(&mut nodes);
    nodes
}

/// `parseSingleToken`: `input` as one mention, emoji or timestamp and nothing else.
pub fn parse_single_token(input: &str, flags: u32) -> Option<Node> {
    fluxer_markdown_parser::parse_single_token(input, flags).map(clean::clean)
}

/// `analyzeMarkdown`: whom and what a text mentions, with places in UTF-16 units.
pub fn analyze(input: &str, flags: u32) -> ContentRefs {
    let context = EmojiContext::parse(&emoji_context::build(input));
    let mut refs = fluxer_markdown_parser::analyze_markdown(input, flags, context, Some(SpanUnits::Utf16));
    refs.links = std::mem::take(&mut refs.links)
        .into_iter()
        .filter_map(|link| {
            let url = clean::link_url(&link.raw_url, link.text_plain.as_deref().unwrap_or_default())?;
            Some(LinkRef { url, ..link })
        })
        .collect();
    refs
}

/// What is directly inside a node: `markdownChildNodes`.
pub fn child_nodes(node: &Node) -> Vec<&Node> {
    match node {
        Node::List { items, .. } => items.iter().flat_map(|item| &item.children).collect(),
        Node::Table { header, rows, .. } => std::iter::once(&**header).chain(rows).collect(),
        Node::Link { text, .. } => text.as_deref().into_iter().collect(),
        other => other.children().unwrap_or_default().iter().collect(),
    }
}
