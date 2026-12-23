// SPDX-License-Identifier: AGPL-3.0-or-later

use markdown_ast::{flags_for, parse, parse_with_spans, resolve_link_url, EmojiKind, MarkdownContext, Node};

fn standard(text: &str) -> Vec<Node> {
    parse(text, flags_for(MarkdownContext::StandardWithJumbo))
}

fn text(content: &str) -> Node {
    Node::Text { content: content.into() }
}

#[test]
fn knows_emojis_by_shape_and_by_name() {
    let names: Vec<String> = standard("👋🏿 :smile:")
        .into_iter()
        .filter_map(|node| match node {
            Node::Emoji { kind: EmojiKind::Standard { name, codepoints, .. }, .. } => Some(format!("{name} {codepoints}")),
            _ => None,
        })
        .collect();
    assert_eq!(names, ["waving_hand::skin-tone-5 1f44b-1f3ff", "smile 1f604"]);
}

#[test]
fn a_link_that_shows_another_address_stays_text() {
    assert_eq!(standard("a [https://a.dk](https://b.dk) b"), [text("a [https://a.dk](https://b.dk) b")]);
    assert_eq!(resolve_link_url("https://user:pw@ex.com/", ""), Some("https://ex.com/".into()));
    assert_eq!(resolve_link_url("javascript:x", "a"), None);
}

#[test]
fn bare_links_must_be_known() {
    let is_link = |text: &str| matches!(standard(text)[..], [Node::Link { .. }]);
    assert!(!is_link("relay.gg/abc"));
    markdown_ast::set_bare_link_bases(|| vec!["relay.gg".into()]);
    assert!(is_link("relay.gg/abc"));
}

#[test]
fn places_count_utf16_units() {
    let nodes = parse_with_spans("😀 **a**", flags_for(MarkdownContext::StandardWithJumbo));
    let span = nodes[2].span().unwrap();
    assert_eq!((span.start, span.inner_start, span.inner_end, span.end), (3, 5, 6, 8));
}
