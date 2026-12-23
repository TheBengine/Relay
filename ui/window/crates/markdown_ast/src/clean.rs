// SPDX-License-Identifier: AGPL-3.0-or-later

//! `cleanNode`: every link gets the address the browser would open, and a link
//! that must not be one becomes its own text again.

use crate::js::trim;
use crate::lru::Lru;
use crate::resolve_link_url::resolve_link_url;
use fluxer_markdown_parser::Node;
use std::cell::RefCell;

const LINK_URLS: usize = 512;

pub fn link_url(raw_url: &str, link_text: &str) -> Option<String> {
    thread_local! {
        static KNOWN: RefCell<Lru<String, Option<String>>> = RefCell::default();
    }
    let key = format!("{}:{raw_url}{link_text}", raw_url.len());
    if let Some(known) = KNOWN.with(|known| known.borrow_mut().get(&key).cloned()) {
        return known;
    }
    let url = resolve_link_url(raw_url, link_text);
    KNOWN.with(|known| {
        let mut known = known.borrow_mut();
        if known.len() >= LINK_URLS {
            known.pop_oldest();
        }
        known.set(key, url.clone());
    });
    url
}

fn text_of(node: &Node, out: &mut String) {
    match node {
        Node::Text { content } => out.push_str(content),
        // A row's cells are not `children` in the source either.
        Node::TableRow { .. } => {}
        other => other.children().unwrap_or_default().iter().for_each(|child| text_of(child, out)),
    }
}

fn clean_children(nodes: &mut Vec<Node>) {
    *nodes = std::mem::take(nodes).into_iter().map(clean).collect();
}

pub fn clean(mut node: Node) -> Node {
    match &mut node {
        Node::Link { text, url, raw_url, source, .. } => {
            let mut shown = String::new();
            if let Some(text) = text {
                text_of(text, &mut shown);
            }
            match link_url(raw_url, &shown) {
                Some(found) => *url = found,
                None => return Node::Text { content: std::mem::take(source) },
            }
            if let Some(text) = text.take() {
                return with_text(node, clean(*text));
            }
        }
        Node::Blockquote { children, .. }
        | Node::Strong { children, .. }
        | Node::Emphasis { children, .. }
        | Node::Underline { children, .. }
        | Node::Strikethrough { children, .. }
        | Node::Spoiler { children, .. }
        | Node::Heading { children, .. }
        | Node::Subtext { children }
        | Node::Sequence { children }
        | Node::TableCell { children }
        | Node::Alert { children, .. } => clean_children(children),
        Node::List { items, .. } => items.iter_mut().for_each(|item| clean_children(&mut item.children)),
        Node::Table { header, rows, .. } => {
            **header = clean(std::mem::replace(&mut **header, Node::Text { content: String::new() }));
            clean_children(rows);
        }
        Node::TableRow { cells } => clean_children(cells),
        Node::Text { .. }
        | Node::CodeBlock { .. }
        | Node::InlineCode { .. }
        | Node::Mention { .. }
        | Node::Timestamp { .. }
        | Node::Emoji { .. } => {}
    }
    node
}

fn with_text(mut link: Node, shown: Node) -> Node {
    if let Node::Link { text, .. } = &mut link {
        *text = Some(Box::new(shown));
    }
    link
}

/// Cleans, then joins what became text again with the texts beside it.
pub fn clean_all(nodes: Vec<Node>) -> Vec<Node> {
    let mut out: Vec<Node> = Vec::with_capacity(nodes.len());
    // Whether the last text in `out` holds a former link.
    let mut last_was_link = false;
    for node in nodes {
        let was_link = matches!(node, Node::Link { .. });
        let node = clean(node);
        let is_former_link = was_link && matches!(node, Node::Text { .. });
        match (out.last_mut(), &node) {
            (Some(Node::Text { content: left }), Node::Text { content: right })
                if (last_was_link || is_former_link) && !keeps_boundary(left, right) =>
            {
                left.push_str(right);
                last_was_link = true;
            }
            _ => {
                out.push(node);
                last_was_link = is_former_link;
            }
        }
    }
    out
}

fn keeps_boundary(left: &str, right: &str) -> bool {
    let is_blank_line = |text: &str| text.contains('\n') && trim(text).is_empty();
    is_malformed_block_text(left)
        || is_malformed_block_text(right)
        || is_blank_line(left)
        || is_blank_line(right)
        || (left.ends_with('\n') && right.starts_with('\n'))
        || left.ends_with("\n\n")
        || right.starts_with("\n\n")
        || (right.contains("\n\n") && (left.ends_with('\n') || right.starts_with('\n')))
}

/// Begins with `#` or `-#`. The source trims first and looks again, which never changes the answer.
pub fn is_malformed_block_text(text: &str) -> bool {
    text.starts_with('#') || text.starts_with("-#")
}
