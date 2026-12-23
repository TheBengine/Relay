// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerBlockquote.ts

use super::blockquote_lines::MultilineBlockquoteMarker;
use super::composer_offsets::{capture_selection_offsets, get_composer_display_text, select_composer_range};
use super::nodes::composer_blockquote_line_node::{
    create_composer_blockquote_line_node, get_composer_line_nodes, is_composer_blockquote_line_node,
};
use super::nodes::composer_blockquote_marker_node::ComposerBlockquoteMarkerNode;
use super::nodes::is_plain_text_leaf;
use crate::core::node::Key;
use crate::core::update::{self, tag};
use crate::core::wide::{Wide, WideBuf};

#[derive(Default)]
pub struct ComposerLine {
    pub nodes: Vec<Key>,
    /// The break before the line.
    pub line_break: Option<Key>,
}

pub fn split_composer_lines(paragraph: Key) -> Vec<ComposerLine> {
    let mut lines = Vec::new();
    let mut line = ComposerLine::default();
    for node in get_composer_line_nodes(paragraph) {
        if node.is_line_break() {
            let next = ComposerLine { nodes: Vec::new(), line_break: Some(node) };
            lines.push(std::mem::replace(&mut line, next));
        } else {
            line.nodes.push(node);
        }
    }
    lines.push(line);
    lines
}

fn should_wrap_line(line: &ComposerLine, quoted: Option<&bool>) -> bool {
    quoted == Some(&true) && line.nodes.first().is_some_and(|first| first.is::<ComposerBlockquoteMarkerNode>())
}

fn blockquote_structure_matches(paragraph: Key, lines: &[ComposerLine], quoted: &[bool]) -> bool {
    let mut children = paragraph.children().into_iter();
    for (index, line) in lines.iter().enumerate() {
        if line.line_break.is_some() && children.next() != line.line_break {
            return false;
        }
        if should_wrap_line(line, quoted.get(index)) {
            let wrapper = children.next().filter(|wrapper| is_composer_blockquote_line_node(*wrapper));
            if wrapper.is_none_or(|wrapper| wrapper.children() != line.nodes) {
                return false;
            }
        } else if line.nodes.iter().any(|node| children.next() != Some(*node)) {
            return false;
        }
    }
    children.next().is_none()
}

pub fn sync_composer_blockquote_lines(paragraph: Key, quoted: &[bool]) {
    if blockquote_structure_matches(paragraph, &split_composer_lines(paragraph), quoted) {
        return;
    }
    let selection = capture_selection_offsets();
    for child in paragraph.children().into_iter().filter(|child| is_composer_blockquote_line_node(*child)) {
        for node in get_composer_line_nodes(child) {
            child.insert_before(node);
        }
        child.remove(false);
    }
    for (index, line) in split_composer_lines(paragraph).iter().enumerate() {
        if let Some(first) = line.nodes.first().filter(|_| should_wrap_line(line, quoted.get(index))) {
            let wrapper = create_composer_blockquote_line_node();
            first.insert_before(wrapper);
            wrapper.append(&line.nodes);
        }
    }
    if let Some(selection) = selection {
        select_composer_range(selection.anchor, selection.focus);
    }
}

fn splice_leading_text(nodes: &[Key], offset: i32, delete: i32, text: &str) -> bool {
    let mut covered: Vec<Key> = Vec::new();
    let mut combined = WideBuf::default();
    for node in nodes.iter().copied() {
        if !is_plain_text_leaf(node) || combined.len() >= offset + delete {
            break;
        }
        covered.push(node);
        combined.push(&node.text_content());
    }
    let Some((first, rest)) = covered.split_first().filter(|_| combined.len() >= offset + delete) else {
        return false;
    };
    first.set_text(combined.done().splice(offset, delete, &text.into()));
    rest.iter().for_each(|node| node.remove(false));
    true
}

fn prefix_composer_line(line: &ComposerLine) {
    match line.nodes.first() {
        Some(first) if is_plain_text_leaf(*first) => {
            first.set_text(Wide::from("> ").concat(&first.text_content()));
        }
        Some(first) => {
            first.insert_before(Key::text("> "));
        }
        None => {
            if let Some(line_break) = line.line_break {
                line_break.insert_after(Key::text("> "));
            }
        }
    }
}

/// The one thing that was changed is a character put in right before the caret.
fn inserted_before_caret(caret: i32) -> bool {
    let Some(editor) = update::editor().filter(|_| !update::has_tag(tag::HISTORIC)) else { return false };
    let previous = editor.state().read(Some(&editor), get_composer_display_text);
    let current = get_composer_display_text();
    caret > 0 && current.len() == previous.len() + 1 && current.splice(caret - 1, 1, &Wide::default()) == previous
}

/// `>>> ` quotes everything below: it becomes `> ` on each of the lines. True when it did.
pub fn rewrite_multiline_blockquote_marker(lines: &[ComposerLine], marker: Option<MultilineBlockquoteMarker>) -> bool {
    let Some(marker) = marker else { return false };
    let index = marker.line as usize;
    let mut line_starts = Vec::with_capacity(lines.len());
    let mut offset = 0;
    for line in lines {
        line_starts.push(offset);
        offset += line.nodes.iter().map(|node| node.text_size()).sum::<i32>() + 1;
    }
    let Some((line, line_start)) = lines.get(index).zip(line_starts.get(index)) else { return false };
    let selection = capture_selection_offsets();
    let marker_start = line_start + marker.indent;
    let is_typed = || {
        let caret = selection.filter(|selection| selection.is_collapsed()).map(|selection| selection.anchor);
        caret.is_some_and(|caret| {
            caret > marker_start && caret <= marker_start + 4 && inserted_before_caret(caret)
        })
    };
    if !marker.splits && !(index + 1 == lines.len() && is_typed()) {
        return false;
    }
    if !splice_leading_text(&line.nodes, marker.indent, 4, "> ") {
        return false;
    }
    lines[index + 1..].iter().for_each(prefix_composer_line);
    if let Some(selection) = selection {
        let map = |value: i32| {
            if value > marker_start && value < marker_start + 4 {
                return marker_start + 2;
            }
            let prefixed = line_starts[index + 1..].iter().filter(|start| value >= **start).count() as i32;
            value - if value >= marker_start + 4 { 2 } else { 0 } + 2 * prefixed
        };
        select_composer_range(map(selection.anchor), map(selection.focus));
    }
    true
}
