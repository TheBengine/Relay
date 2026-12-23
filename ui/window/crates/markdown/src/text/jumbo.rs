// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/markdown/JumboDetector.ts

use crate::lookup::lookup;
use base::unicode_emojis::shortcode_prefix;
use markdown_ast::{child_nodes, js, Node};

const MAX_JUMBO_EMOJI_COUNT: usize = 30;

/// Whether a message is nothing but emojis, which are then drawn large.
pub fn should_render_as_jumbo_emojis(nodes: &[Node]) -> bool {
    if lookup().settings().message_display_compact {
        return false;
    }
    let mut count = 0;
    for node in nodes {
        match node {
            Node::Emoji { .. } => count += 1,
            Node::Text { content } if shortcode_prefix(content).is_some() => count += 1,
            Node::Text { content } if js::trim(content).is_empty() => continue,
            _ => return false,
        }
        if count > MAX_JUMBO_EMOJI_COUNT {
            return false;
        }
    }
    count > 0
}

// From fluxer_app/src/features/messaging/components/markdown/renderers/index.tsx
pub fn exceeds_emoji_count(nodes: &[Node], limit: usize) -> bool {
    fn count(node: &Node, left: &mut usize) -> bool {
        if matches!(node, Node::Emoji { .. }) {
            let full = *left == 0;
            *left = left.saturating_sub(1);
            return full;
        }
        child_nodes(node).into_iter().any(|child| count(child, left))
    }
    let mut left = limit;
    nodes.iter().any(|node| count(node, &mut left))
}

#[cfg(test)]
mod tests {
    use super::*;
    use markdown_ast::{flags_for, parse, MarkdownContext};

    fn nodes(text: &str) -> Vec<Node> {
        parse(text, flags_for(MarkdownContext::StandardWithJumbo))
    }

    #[test]
    fn only_emojis() {
        let jumbo = |text: &str| should_render_as_jumbo_emojis(&nodes(text));
        assert_eq!(["👋", "👋 <:cat:23>\n👋", "a 👋", "", "**👋**"].map(jumbo), [true, true, false, false, false]);
        assert!(jumbo(&"👋".repeat(30)) && !jumbo(&"👋".repeat(31)));
    }

    #[test]
    fn many_emojis() {
        let text = format!("- {}\n- **👋**", "👋".repeat(9));
        assert!(!exceeds_emoji_count(&nodes(&text), 10) && exceeds_emoji_count(&nodes(&text), 9));
    }
}
