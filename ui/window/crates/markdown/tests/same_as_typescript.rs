// SPDX-License-Identifier: AGPL-3.0-or-later

//! Writes what became of many texts, for a comparison with the TypeScript, as in `markdown_ast`:
//! `TEXT_CORPUS=in.json TEXT_DUMP=out.txt cargo test -p markdown -- --ignored`.

use markdown::text::ansi::convert_ansi_to_html;
use markdown::text::jumbo::{exceeds_emoji_count, should_render_as_jumbo_emojis};
use markdown::text::plaintext::{normalise_url_for_comparison, parse_and_render_to_plaintext, PlaintextOptions};
use markdown::text::refs::parse_message_markdown_refs;
use markdown_ast::{flags_for, parse, MarkdownContext};
use serde_json::{json, Value};

#[test]
#[ignore]
fn dump() {
    let texts = std::fs::read_to_string(std::env::var("TEXT_CORPUS").unwrap()).unwrap();
    let texts: Vec<String> = serde_json::from_str(&texts).unwrap();
    let base = PlaintextOptions::default;
    let kinds = [
        base(),
        PlaintextOptions { preserve_markdown: true, ..base() },
        PlaintextOptions { hide_spoilers: true, include_link_urls: true, include_emoji_names: false, ..base() },
        PlaintextOptions { resolve_from_stores: false, hidden_spoiler_text: Some("x".into()), ..base() },
    ];
    let mut out = String::new();
    for text in &texts {
        let flags = flags_for(MarkdownContext::StandardWithJumbo);
        let nodes = parse(text, flags);
        let refs = parse_message_markdown_refs(text);
        let links: Vec<_> = refs.links.iter().map(|link| json!([link.url, link.escaped, link.in_spoiler])).collect();
        let mut line: Vec<Value> =
            kinds.iter().map(|options| parse_and_render_to_plaintext(text, flags, options).into()).collect();
        line.push(convert_ansi_to_html(text).into());
        line.push(should_render_as_jumbo_emojis(&nodes).into());
        line.push(exceeds_emoji_count(&nodes, 1).into());
        line.push(json!([links, refs.emojis.len(), refs.mentions.len()]));
        line.push(normalise_url_for_comparison(text).into());
        out += &serde_json::to_string(&line).unwrap();
        out.push('\n');
    }
    std::fs::write(std::env::var("TEXT_DUMP").unwrap(), out).unwrap();
}
