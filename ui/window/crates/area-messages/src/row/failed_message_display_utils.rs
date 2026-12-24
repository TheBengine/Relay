// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/FailedMessageDisplayUtils.ts

use markdown_ast::Node;

fn node_has_styleable_text(node: &Node) -> bool {
    match node {
        Node::Text { content } => !content.trim().is_empty(),
        Node::Link { text: None, url, .. } => !url.trim().is_empty(),
        Node::CodeBlock { .. } | Node::InlineCode { .. } | Node::Timestamp { .. } => true,
        Node::Mention { .. } | Node::Emoji { .. } => false,
        _ => markdown_ast::child_nodes(node).into_iter().any(node_has_styleable_text),
    }
}

/// Is there text that can turn red when a message was not sent?
pub fn has_styleable_message_text(nodes: &[Node]) -> bool {
    nodes.iter().any(node_has_styleable_text)
}
