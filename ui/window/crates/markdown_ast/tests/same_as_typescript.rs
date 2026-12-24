// SPDX-License-Identifier: AGPL-3.0-or-later

//! Reads many texts and writes what became of them, for a comparison with the
//! TypeScript (`fluxer_app/src/lib/markdown`), side by side:
//! `AST_CORPUS=in.json AST_DUMP=out.txt cargo test -p markdown_ast --release -- --ignored`.

use markdown_ast::{MarkdownContext, Node};
use serde_json::{json, Value};

fn spans(node: &Node, value: &mut Value, with: bool) {
    let object = value.as_object_mut().unwrap();
    if let (Some(span), true) = (node.span(), with) {
        object.insert("span".into(), json!([span.start, span.end]));
        if !span.is_token() {
            object.insert("inner".into(), json!([span.inner_start, span.inner_end]));
        }
    }
    object.remove("rawUrl");
    object.remove("source");
    let child = |node: &Node, value: Option<&mut Value>| spans(node, value.unwrap(), with);
    match node {
        Node::List { items, .. } => {
            for (at, item) in items.iter().enumerate() {
                for (n, node) in item.children.iter().enumerate() {
                    child(node, value.pointer_mut(&format!("/items/{at}/children/{n}")));
                }
            }
        }
        Node::Table { header, rows, .. } => {
            child(header, value.pointer_mut("/header"));
            rows.iter().enumerate().for_each(|(at, row)| child(row, value.pointer_mut(&format!("/rows/{at}"))));
        }
        Node::Link { text: Some(text), .. } => child(text, value.pointer_mut("/text")),
        other => {
            let name = if matches!(other, Node::TableRow { .. }) { "cells" } else { "children" };
            for (at, node) in other.children().unwrap_or_default().iter().enumerate() {
                child(node, value.pointer_mut(&format!("/{name}/{at}")));
            }
        }
    }
}

fn show(nodes: &[Node], with: bool) -> Value {
    let shown = nodes.iter().map(|node| {
        let mut value = serde_json::to_value(node).unwrap();
        spans(node, &mut value, with);
        value
    });
    shown.collect()
}

#[test]
#[ignore]
fn dump() {
    let texts: Vec<String> =
        serde_json::from_str(&std::fs::read_to_string(std::env::var("AST_CORPUS").unwrap()).unwrap()).unwrap();
    markdown_ast::set_bare_link_bases(|| vec!["relay.gg".into(), "https://inv.example.com".into()]);
    let contexts = [
        MarkdownContext::StandardWithJumbo,
        MarkdownContext::RestrictedInlineReply,
        MarkdownContext::RestrictedUserBio,
        MarkdownContext::RestrictedEmbedDescription,
        MarkdownContext::RestrictedInlinePreview,
    ];
    let mut out = String::new();
    for text in &texts {
        let mut line: Vec<Value> =
            contexts.iter().map(|c| show(&markdown_ast::parse(text, markdown_ast::flags_for(*c)), false)).collect();
        let flags = markdown_ast::flags_for(contexts[0]);
        line.push(show(&markdown_ast::parse_with_spans(text, flags), true));
        line.push(serde_json::to_value(markdown_ast::analyze(text, flags)).unwrap());
        let token = markdown_ast::parse_single_token(text, flags);
        line.push(token.map_or(Value::Null, |node| show(&[node], true)[0].take()));
        line.push(markdown_ast::web::decode_non_ascii_for_display(text).into());
        out += &serde_json::to_string(&line).unwrap();
        out.push('\n');
    }
    std::fs::write(std::env::var("AST_DUMP").unwrap(), out).unwrap();
}
