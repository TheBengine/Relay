// SPDX-License-Identifier: AGPL-3.0-or-later

//! No CSS may stop the window: it is kept, and read again at every start.

use super::code::buffer::{byte_at, Buffer, Kind, Selected, Selection};
use super::code::commands::{self, Edit, Indent, Reach};
use super::code::lines::{foldable, lines};
use super::code::lint::errors;
use super::code::tree::Tree;
use super::format::{format_css, same_place};
use super::outline::css_outline;
use super::specificity::selector_specificity;
use crate::themes::css_variables::{extract_theme_variable_overrides, remove_theme_variable_overrides, update_css_for_variable};
use base::random_text::{survives, RandomText};

const PIECES: &[&str] = &[
    "{", "}", "(", ")", "[", "]", ";", ":", "::", ",", ".a", "#b", "#fff", "#12", "--x", "--brand-primary: red;", "var(--x)", "var(", ":root", ":root {", "a", ">", "+", "~", "*", "&", "@media", "@media (min-width: 1px) and", "@import url(", "url(a b)", "\"", "'", "\\", "/*", "*/", "/", "!important", "!",
    "color: red", "color: rgba(1, 2, 3, .4)", "hsl(1deg 2% 3%)", "rgb(", "1e", "1e9px", "-.5em", "+", "-", "10%", "calc(1px + 2px)", ":not(", ":nth-child(2n + 1 of", "[a=\"b\" i]", "@supports not (", "@keyframes x { from", "U+26", "<!--", "-->", "=",
];

#[test]
fn any_css() {
    survives(4_000, PIECES, 16, |text, random| {
        let tree = Tree::parse(text);
        errors(text, &tree);
        css_outline(text, &tree);
        let place = base::text::byte_of_utf16(text, random.below(text.len() + 1));
        let tidy = format_css(text, "  ", 2);
        same_place(text, place, &tidy);
        selector_specificity(text);
    });
}

#[test]
fn any_variable() {
    survives(4_000, PIECES, 8, |text, _| {
        extract_theme_variable_overrides(text);
        remove_theme_variable_overrides(text);
        update_css_for_variable(text, "--x", Some("red"));
        update_css_for_variable(text, "--x", None);
    });
}

/// Some places in the text, as a mouse and Alt choose them.
fn somewhere(text: &str, random: &mut RandomText) -> Selection {
    let mut place = || byte_at(text, random.below(text.len() + 1));
    let mut ranges: Vec<Selected> = (0..3).map(|_| Selected { anchor: place(), head: place() }).collect();
    ranges.truncate(1 + random.below(3));
    let main = random.below(ranges.len());
    Selection::of(ranges, main)
}

fn key(buffer: &Buffer, tree: &Tree, random: &mut RandomText) -> Option<Edit> {
    let indent = Indent { tab_size: 1 + random.below(8), with_tabs: random.below(3) == 0 };
    let forward = random.below(2) == 0;
    let by = [Reach::Letter, Reach::Word, Reach::Line][random.below(3)];
    match random.below(14) {
        0 => Some(commands::paste(buffer, PIECES[random.below(PIECES.len())])),
        1 | 2 => Some(commands::type_text(buffer, tree, ["{", "}", "(", "\"", "'", "a", "æ", "🎉", ")", ":"][random.below(10)])),
        3 | 4 => Some(commands::new_line(buffer, tree, &indent)),
        5 | 6 => commands::delete(buffer, forward, by, &indent),
        7 => Some(if forward { commands::indent_more(buffer, &indent) } else { commands::indent_less(buffer, &indent) }),
        8 => Some(commands::toggle_comment(buffer)),
        9 => commands::move_lines(buffer, forward),
        10 => Some(commands::copy_lines(buffer, forward)),
        11 => Some(commands::delete_lines(buffer)),
        12 => Some(commands::blank_line(buffer, tree, &indent)),
        _ => commands::step_number(buffer, tree, [-10.0, -0.1, 1.0][random.below(3)]),
    }
}

#[test]
fn any_keys_in_the_editor() {
    survives(1_500, PIECES, 16, |text, random| {
        let mut buffer = Buffer::new(text);
        for now in 0..12 {
            buffer.select(somewhere(&buffer.text, random));
            let tree = Tree::parse(&buffer.text);
            let head = buffer.selection.main().head;
            commands::matching_bracket(&buffer, &tree, head);
            commands::word_at(&buffer, head);
            commands::select_lines(&buffer);
            commands::select_next_occurrence(&buffer);
            foldable(&buffer.text, &tree, buffer.line_start(head));
            lines(&buffer.text, &tree, &[], &[], &[]);
            let (before, chosen) = (buffer.text.clone(), buffer.selection.clone());
            let mut done = None;
            match random.below(10) {
                0 => drop(buffer.undo()),
                1 => drop(buffer.redo()),
                2 => buffer.change_from_outside(&random.text(PIECES, 8)),
                3 => buffer = Buffer::from_json(&buffer.text, &buffer.to_json()),
                _ => {
                    if let Some(edit) = key(&buffer, &tree, random) {
                        done = Some(edit.changes.clone());
                        let in_order = edit.changes.windows(2).all(|two| two[0].to <= two[1].from);
                        assert!(in_order, "{before:?} {chosen:?} {done:?}");
                        buffer.change(&edit.changes, edit.selection, edit.kind, f64::from(now));
                    }
                }
            }
            let is_place = |place: usize| buffer.text.is_char_boundary(place);
            assert!(buffer.selection.ranges.iter().all(|range| is_place(range.anchor) && is_place(range.head)), "{before:?} {chosen:?} {done:?} {:?}", buffer.selection);
        }
        while buffer.undo().is_some() {}
        while buffer.redo().is_some() {}
        buffer.change(&commands::insert(&buffer, "x", Kind::Typed).changes, None, Kind::Typed, 0.0);
    });
}
