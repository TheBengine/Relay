// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

const TABS: Indent = Indent { tab_size: 4, with_tabs: true };

/// `|` is the cursor, or both ends of the selection.
fn at(marked: &str) -> Buffer {
    let places: Vec<usize> = marked.match_indices('|').enumerate().map(|(count, (at, _))| at - count).collect();
    let mut buffer = Buffer::new(&marked.replace('|', ""));
    buffer.selection = Selection::one(places[0], places[places.len() - 1]);
    buffer
}
fn shown(buffer: &Buffer) -> String {
    let mut text = buffer.text.clone();
    let range = buffer.selection.main();
    text.insert(range.to(), '|');
    if !range.is_empty() {
        text.insert(range.from(), '|');
    }
    text
}
fn after(marked: &str, edit: impl Fn(&Buffer, &Tree) -> Edit) -> String {
    let mut buffer = at(marked);
    let edit = edit(&buffer, &Tree::parse(&buffer.text));
    buffer.change(&edit.changes, edit.selection, edit.kind, 0.0);
    shown(&buffer)
}
fn typed(marked: &str, text: &str) -> String {
    after(marked, |buffer, tree| type_text(buffer, tree, text))
}

#[test]
fn brackets_come_in_pairs() {
    assert_eq!(typed("a |", "{"), "a {|}");
    assert_eq!(typed("a {|}", "}"), "a {}|");
    assert_eq!(typed("a |b", "("), "a (|b");
    assert_eq!(typed("|ab|", "("), "(|ab|)");
    assert_eq!(typed("a { b: |; }", "\""), "a { b: \"|\"; }");
    assert_eq!(typed("a { b: \"c|\"; }", "\""), "a { b: \"c\"|; }");
    assert_eq!(typed("a { b: c|; }", "'"), "a { b: c'|; }");
    assert_eq!(after("a {|}", |buffer, _| delete(buffer, false, Reach::Letter, &TABS).unwrap()), "a |");
}

#[test]
fn a_new_line_is_indented() {
    let enter = |marked| after(marked, |buffer, tree| new_line(buffer, tree, &TABS));
    assert_eq!(enter("a {|}"), "a {\n\t|\n}");
    assert_eq!(enter("a {\n\tb: c;|\n}"), "a {\n\tb: c;\n\t|\n}");
    assert_eq!(enter("a {\n\tb: c;\n}|"), "a {\n\tb: c;\n}\n|");
    assert_eq!(enter("@media x {\n\ta {|\n"), "@media x {\n\ta {\n\t\t|\n");
    assert_eq!(typed("a {\n\t|", "}"), "a {\n}|");
}

#[test]
fn lines_are_indented_moved_copied_and_deleted() {
    assert_eq!(after("a\n|b\nc|", |buffer, _| indent_more(buffer, &TABS)), "a\n\t|b\n\tc|");
    assert_eq!(after("\ta\n    b|", |buffer, _| indent_less(buffer, &TABS)), "\ta\nb|");
    assert_eq!(after("a\nb|\nc", |buffer, _| move_lines(buffer, true).unwrap()), "a\nc\nb|");
    assert_eq!(after("a\nb|\nc", |buffer, _| move_lines(buffer, false).unwrap()), "b|\na\nc");
    assert!(move_lines(&at("a|"), true).is_none());
    assert_eq!(after("a|\nb", |buffer, _| copy_lines(buffer, true)), "a\na|\nb");
    assert_eq!(after("a|\nb", |buffer, _| copy_lines(buffer, false)), "a|\na\nb");
    assert_eq!(after("a\nb|\nc", |buffer, _| delete_lines(buffer)), "a\n|c");
}

#[test]
fn comments_come_and_go() {
    assert_eq!(after("\ta: b;|", |buffer, _| toggle_comment(buffer)), "\t/* a: b;| */");
    assert_eq!(after("\t/* a: b;| */", |buffer, _| toggle_comment(buffer)), "\ta: b;|");
}

#[test]
fn numbers_go_up_and_down() {
    let step = |marked, by| after(marked, |buffer, tree| step_number(buffer, tree, by).unwrap());
    assert_eq!(step("a { b: 1|2px }", 1.0), "a { b: 13|px }");
    assert_eq!(step("a { b: 1.25em| }", -0.1), "a { b: 1.15em| }");
    assert_eq!(step("a { b: |-5 }", 10.0), "a { b: 5| }");
    let buffer = at("a { b: c| }");
    assert!(step_number(&buffer, &Tree::parse(&buffer.text), 1.0).is_none());
}

#[test]
fn words_and_lines_are_reached() {
    let to = |marked: &str, forward, by| {
        let buffer = at(marked);
        reach(&buffer, buffer.selection.main().head, forward, by)
    };
    assert_eq!(to("ab-c d|", false, Reach::Word), 5);
    assert_eq!(to("ab-c |d", false, Reach::Word), 0);
    assert_eq!(to("|ab-c d", true, Reach::Word), 4);
    assert_eq!(to("  ab|", false, Reach::Line), 2);
    assert_eq!(to("  |ab", false, Reach::Line), 0);
}

#[test]
fn the_same_word_is_selected_again() {
    let mut buffer = at("a|b cab ab");
    buffer.selection = select_next_occurrence(&buffer).unwrap();
    assert_eq!(shown(&buffer), "|ab| cab ab");
    buffer.selection = select_next_occurrence(&buffer).unwrap();
    buffer.selection = select_next_occurrence(&buffer).unwrap();
    assert_eq!(buffer.selection.ranges.iter().map(|range| range.from()).collect::<Vec<_>>(), [0, 4, 7]);
    assert!(select_next_occurrence(&buffer).is_none());
}

#[test]
fn brackets_find_each_other() {
    let find = |marked: &str| {
        let buffer = at(marked);
        matching_bracket(&buffer, &Tree::parse(&buffer.text), buffer.selection.main().head)
    };
    assert_eq!(find("a {| b: c(d) }"), Some((2, Some(12))));
    assert_eq!(find("a { b: c(d) }|"), Some((12, Some(2))));
    assert_eq!(find("a {|"), Some((2, None)));
    assert_eq!(find("a| {}"), None);
}
