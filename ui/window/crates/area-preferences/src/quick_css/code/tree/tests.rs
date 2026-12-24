// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

fn faults(text: &str) -> Vec<(Fault, &str)> {
    Tree::parse(text).problems.iter().map(|problem| (problem.fault, &text[problem.from..problem.to])).collect()
}
fn found(text: &str, kind: Kind) -> Vec<&str> {
    let tree = Tree::parse(text);
    (0..tree.nodes.len()).filter(|index| tree.kind(*index) == kind).map(|index| tree.text(index, text)).collect()
}

#[test]
fn good_css_has_no_problems() {
    for text in [
        "",
        "/* x */ a, .b > #c:not(.d, [e=\"f\"])::before { color: red !important; --x: { a: b }; width: calc(1px + 2%) }",
        "@media (max-width: 600px) and (width >= 3em), not print { :root { --a: 1; } }",
        "@import url(http://a.b/c?d=e) layer(x.y) supports(display: grid);\n@layer a, b.c;",
        "@keyframes spin { from, 20% { top: 0 } to { top: 1px; } }",
        ".a { &:hover { color: rgb(1 2 3 / 50%); } .b & { top: 0 } > c { left: -.5em } }",
        "@font-face { font-family: \"x\"; src: url(\"y\") format(woff2), local(z); }",
        ":nth-child(2n + 1) { grid-area: 1 / 2 / 3; transition: all .2s, top 1s }",
        "@supports (display: grid) { a { b: c } } @container side (width > 3px) { a { b: url() } }",
        "a{b:url(data:image/svg+xml;utf8,<svg>'/*x)}",
    ] {
        assert_eq!(faults(text), [], "{text}");
    }
}

#[test]
fn faults_say_what_is_missing() {
    assert_eq!(faults(".a { color: red;"), [(Fault::OpenBlock, "{")]);
    assert_eq!(faults(".a { color: red; } }"), [(Fault::StrayBrace, "}")]);
    assert_eq!(faults(".a { color: red\n  width: 1px; }"), [(Fault::MissingSemicolon, "red")]);
    assert_eq!(faults(".a {\n  color red;\n}"), [(Fault::MissingColon, "color red;")]);
    assert_eq!(faults(".a { content: \"x; }").first(), Some(&(Fault::OpenString, "\"")));
}

#[test]
fn nodes_have_the_names_of_the_grammar() {
    let text = ".a:hover, b { colour: var(--x, #fff); margin: 1.5em auto }";
    assert_eq!(found(text, Kind::ClassName), ["a"]);
    assert_eq!(found(text, Kind::Selector), [".a:hover", "b"]);
    assert_eq!(found(text, Kind::PseudoClassName), ["hover"]);
    assert_eq!(found(text, Kind::PropertyName), ["colour", "margin"]);
    assert_eq!(found(text, Kind::ArgList), ["(--x, #fff)"]);
    assert_eq!(found(text, Kind::ColorLiteral), ["#fff"]);
    assert_eq!(found(text, Kind::Unit), ["em"]);
    assert_eq!(found("[data-flx=\"a\" i]{}", Kind::AttributeName), ["data-flx"]);
    let tree = Tree::parse(text);
    let at = tree.at(text.find("auto").unwrap() + 4, true);
    assert_eq!(tree.up(at).map(|index| tree.kind(index)).collect::<Vec<_>>(), [
        Kind::ValueName, Kind::Declaration, Kind::Block, Kind::RuleSet, Kind::StyleSheet,
    ]);
}

#[test]
fn any_start_of_a_text_can_be_read() {
    let text = "@media (a: b) { .c[d='é'] { --e: url(f'g) h(1px, \"i\\\"\") !important; } } /* j */ @k l;";
    for end in (0..=text.len()).filter(|end| text.is_char_boundary(*end)) {
        Tree::parse(&text[..end]);
        Tree::parse(&text[end..]);
    }
}
