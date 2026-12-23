// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/markdown/parser/AstUtils.ts

use crate::clean::is_malformed_block_text;
use crate::js::trim;
use fluxer_markdown_parser::Node;

/// `flattenAST`: bold inside bold becomes one, texts beside each other too.
/// As in the source, a text of only one node stays as it is.
pub fn flatten(nodes: &mut Vec<Node>) {
    if nodes.len() <= 1 {
        return;
    }
    nodes.iter_mut().for_each(flatten_node);
    flatten_children(nodes, false);
}

fn formatting(node: &mut Node) -> Option<&mut Vec<Node>> {
    match node {
        Node::Strong { children, .. }
        | Node::Emphasis { children, .. }
        | Node::Underline { children, .. }
        | Node::Strikethrough { children, .. }
        | Node::Spoiler { children, .. }
        | Node::Sequence { children } => Some(children),
        _ => None,
    }
}

fn flatten_all(children: &mut Vec<Node>, inside_blockquote: bool) {
    children.iter_mut().for_each(flatten_node);
    flatten_children(children, inside_blockquote);
}

fn flatten_node(node: &mut Node) {
    if let Some(children) = formatting(node) {
        return flatten_all(children, false);
    }
    match node {
        Node::Heading { children, .. }
        | Node::Subtext { children }
        | Node::TableCell { children }
        | Node::Alert { children, .. } => flatten_all(children, false),
        Node::Blockquote { children, .. } => flatten_all(children, true),
        Node::List { items, .. } => items.iter_mut().for_each(|item| flatten_all(&mut item.children, false)),
        Node::Link { text: Some(text), .. } => {
            flatten_node(text);
            if let Node::Sequence { children } = &mut **text {
                flatten_all(children, false);
            }
        }
        Node::Table { header, rows, .. } => {
            flatten_node(header);
            rows.iter_mut().for_each(flatten_node);
        }
        Node::TableRow { cells } => cells.iter_mut().for_each(flatten_node),
        _ => {}
    }
}

fn flatten_children(nodes: &mut Vec<Node>, inside_blockquote: bool) {
    if nodes.len() <= 1 {
        return;
    }
    for node in nodes.iter_mut() {
        let kind = std::mem::discriminant(node);
        if let Some(children) = formatting(node) {
            flatten_same_type(children, kind);
        }
    }
    combine_adjacent_texts(nodes, inside_blockquote);
    remove_empty_texts_between_alerts(nodes);
}

fn flatten_same_type(children: &mut Vec<Node>, kind: std::mem::Discriminant<Node>) {
    let is_same = |child: &Node| std::mem::discriminant(child) == kind;
    if children.len() <= 1 || !children.iter().any(is_same) {
        return;
    }
    let mut out = Vec::with_capacity(children.len());
    for mut child in std::mem::take(children) {
        match if is_same(&child) { formatting(&mut child) } else { None } {
            Some(inner) => out.append(inner),
            None => out.push(child),
        }
    }
    *children = out;
}

fn combine_adjacent_texts(nodes: &mut Vec<Node>, inside_blockquote: bool) {
    let is_text = |node: &Node| matches!(node, Node::Text { .. });
    let any_adjacent = nodes.windows(2).any(|pair| pair.iter().all(is_text));
    // Inside a quote the source goes on, to drop empty texts.
    if nodes.len() <= 1 || (!any_adjacent && !inside_blockquote) {
        return;
    }
    let mut out: Vec<Node> = Vec::with_capacity(nodes.len());
    let mut open: Option<String> = None;
    let close = |open: &mut Option<String>, out: &mut Vec<Node>| {
        if let Some(content) = open.take().filter(|content| !inside_blockquote || !content.is_empty()) {
            out.push(Node::Text { content });
        }
    };
    for node in std::mem::take(nodes) {
        let Node::Text { content } = node else {
            close(&mut open, &mut out);
            out.push(node);
            continue;
        };
        if inside_blockquote {
            open.get_or_insert_default().push_str(&content);
        } else if is_malformed_block_text(&content) {
            close(&mut open, &mut out);
            out.push(Node::Text { content });
        } else if open.is_some() && content.contains("\n\n") {
            close(&mut open, &mut out);
            out.push(Node::Text { content });
        } else {
            open.get_or_insert_default().push_str(&content);
        }
    }
    close(&mut open, &mut out);
    *nodes = out;
}

fn remove_empty_texts_between_alerts(nodes: &mut Vec<Node>) {
    let is_alert = |node: Option<&Node>| matches!(node, Some(Node::Alert { .. }));
    let is_between = |at: usize| {
        at > 0
            && matches!(&nodes[at], Node::Text { content } if trim(content).is_empty())
            && is_alert(nodes.get(at - 1))
            && is_alert(nodes.get(at + 1))
    };
    let keep: Vec<bool> = (0..nodes.len()).map(|at| !is_between(at)).collect();
    if keep.contains(&false) {
        let mut keep = keep.into_iter();
        nodes.retain(|_| keep.next().unwrap_or(true));
    }
}
