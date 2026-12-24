// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/blockquoteLines.ts

pub use super::blockquote_paste::{plan_blockquote_paste, PastedText};
use super::code_block_indent::{find_code_block_bodies, CodeBlockBody};
use super::cut::{grapheme_end, is_whole_grapheme, word_end};
use super::markdown_spans::{
    is_newline, MarkdownHl, MarkdownRole, MarkdownSpan, SourceRange, DEFAULT_COMPOSER_MARKDOWN_FLAGS,
};
use super::parser::{parse, shows_same, Node, ParserFlags};
use crate::core::wide::{Wide, WideBuf};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockquoteLine {
    pub start: i32,
    pub content_start: i32,
    pub end: i32,
}

/// `line` is the number of the line, from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MultilineBlockquoteMarker {
    pub line: i32,
    pub indent: i32,
    pub splits: bool,
}

/// For every line where its `> ` ends, counted from the line's start; 0 is no such mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockquoteMarkers {
    pub marker_ends: Vec<i32>,
    pub multiline: Option<MultilineBlockquoteMarker>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockquoteEdit {
    pub start: i32,
    pub end: i32,
    pub text: Wide,
    pub caret: i32,
}

named! {
    pub enum BlockquoteDeleteUnit {
        Character = "character",
        Word = "word",
        Line = "line",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockquoteSelection {
    pub anchor: i32,
    pub focus: i32,
}

pub(super) const CONTINUATION: &str = "\n> ";
pub(super) const SINGLE_QUOTE_MARKER: &str = "> ";
const MULTILINE_QUOTE_MARKER: &str = ">>> ";

pub(super) fn scan_allowed_code_blocks(text: &Wide, parser_flags: u32) -> Vec<CodeBlockBody> {
    if (parser_flags & ParserFlags::ALLOW_CODE_BLOCKS) == 0 {
        Vec::new()
    } else {
        find_code_block_bodies(text, parser_flags)
    }
}

pub(super) fn quote_marker_ends(spans: &[MarkdownSpan]) -> HashMap<i32, i32> {
    spans
        .iter()
        .filter(|span| span.role == MarkdownRole::Marker && (span.format & MarkdownHl::BLOCKQUOTE_MARKER) != 0)
        .map(|span| (span.start, span.end))
        .collect()
}

/// The text with the `>>> ` that ends at `marker_end` of its line written as a `> ` for each line.
fn split_multiline_marker(lines: &[Wide], line: usize, marker_end: i32) -> Wide {
    let mut out = WideBuf::default();
    for (index, text) in lines.iter().enumerate() {
        if index > 0 {
            out.push_str("\n");
        }
        if index < line {
            out.push(text);
        } else if index > line {
            out.push_str(SINGLE_QUOTE_MARKER);
            out.push(text);
        } else {
            out.push(&text.head(marker_end - 4));
            out.push_str(SINGLE_QUOTE_MARKER);
            out.push(&text.tail(marker_end));
        }
    }
    out.done()
}

pub(super) fn is_inside_code_block(blocks: &[CodeBlockBody], offset: i32) -> bool {
    blocks.iter().any(|block| block.start <= offset && offset <= block.end)
}

fn is_empty_line(line: &BlockquoteLine) -> bool {
    line.content_start == line.end
}

fn is_directly_above(upper: &BlockquoteLine, lower: &BlockquoteLine) -> bool {
    upper.end.saturating_add(1) == lower.start
}

fn is_multiline_marker(line: &Wide, marker_end: i32) -> bool {
    line.head(marker_end).trim_start().starts_with(MULTILINE_QUOTE_MARKER)
}

/// `/^[ \t\r]*$/`
fn is_blank_line(line: &Wide) -> bool {
    line.units().iter().all(|unit| matches!(*unit, 0x20 | 0x09 | 0x0d))
}

/// `/^[ \t]*(?:> [ \t]*)?$/`
fn is_droppable_trailing_line(line: &Wide) -> bool {
    let is_pad = |unit: &u16| matches!(*unit, 0x20 | 0x09);
    let pad = line.units().iter().take_while(|unit| is_pad(unit)).count() as i32;
    let rest = line.tail(pad);
    rest.is_empty() || (rest.starts_with(SINGLE_QUOTE_MARKER) && rest.tail(2).units().iter().all(is_pad))
}

pub fn find_blockquote_markers(
    source: &Wide,
    spans: &[MarkdownSpan],
    parser_flags: u32,
    max_wire_length: Option<i32>,
) -> BlockquoteMarkers {
    let lines = source.split('\n');
    let ends = scan_marker_ends(source, &lines, spans, parser_flags);
    let is_multiline = |index: usize| is_multiline_marker(&lines[index], ends[index]);
    let marker_ends = ends.iter().enumerate().map(|(index, end)| if is_multiline(index) { 0 } else { *end }).collect();
    let Some(line) = (0..lines.len()).find(|index| is_multiline(*index)) else {
        return BlockquoteMarkers { marker_ends, multiline: None };
    };
    let split_length = source.len() - 2 + 2 * (lines.len() - line - 1) as i32;
    let flags = parser_flags & DEFAULT_COMPOSER_MARKDOWN_FLAGS;
    let renders_same_split = || {
        let nodes = parse(source, flags);
        matches!(nodes.last(), Some(Node::Blockquote { .. }))
            && shows_same(&nodes, &parse(&split_multiline_marker(&lines, line, ends[line]), flags))
    };
    let splits = (line == 0 || ends[line - 1] == 0)
        && !lines.last().is_some_and(is_blank_line)
        && max_wire_length.is_none_or(|most| split_length <= most)
        && renders_same_split();
    let multiline = MultilineBlockquoteMarker { line: line as i32, indent: ends[line] - 4, splits };
    BlockquoteMarkers { marker_ends, multiline: Some(multiline) }
}

fn scan_marker_ends(source: &Wide, lines: &[Wide], spans: &[MarkdownSpan], parser_flags: u32) -> Vec<i32> {
    let marker_end_by_start = quote_marker_ends(spans);
    let mut blocks = scan_allowed_code_blocks(source, parser_flags);
    blocks.sort_by_key(|block| block.start);
    let mut blocks = blocks.into_iter().peekable();
    let mut line_start = 0;
    let mut covered_until = -1;
    let ends = lines.iter().map(|line| {
        while let Some(block) = blocks.next_if(|block| block.start <= line_start) {
            covered_until = covered_until.max(block.end);
        }
        let end = match marker_end_by_start.get(&line_start) {
            Some(marker_end) if covered_until < line_start => (*marker_end).min(line_start + line.len()) - line_start,
            _ => 0,
        };
        line_start += line.len() + 1;
        end
    });
    ends.collect()
}

pub fn plan_blockquote_line_break(
    text: &Wide,
    lines: &[BlockquoteLine],
    caret: i32,
    parser_flags: u32,
) -> Option<BlockquoteEdit> {
    if is_inside_code_block(&scan_allowed_code_blocks(text, parser_flags), caret) {
        return None;
    }
    let index = lines.iter().position(|line| line.content_start <= caret && caret <= line.end)?;
    let line = &lines[index];
    let continues = |at: usize| at > 0 && is_directly_above(&lines[at - 1], &lines[at]);
    if !is_empty_line(line) || !continues(index) {
        let caret_after = caret.saturating_add(CONTINUATION.len() as i32);
        return Some(BlockquoteEdit { start: caret, end: caret, text: CONTINUATION.into(), caret: caret_after });
    }
    let mut top = index;
    while continues(top) && is_empty_line(&lines[top - 1]) {
        top -= 1;
    }
    let start = lines[top].start;
    Some(BlockquoteEdit { start, end: line.content_start, text: Wide::default(), caret: start })
}

/// Takes `start..end` away and leaves the caret at `start`.
fn deletion(start: i32, end: i32) -> Option<BlockquoteEdit> {
    Some(BlockquoteEdit { start, end, text: Wide::default(), caret: start })
}

pub fn plan_blockquote_backspace(
    text: &Wide,
    lines: &[BlockquoteLine],
    caret: i32,
    parser_flags: u32,
) -> Option<BlockquoteEdit> {
    if is_inside_code_block(&scan_allowed_code_blocks(text, parser_flags), caret) {
        return None;
    }
    if let Some(line) = lines.iter().find(|line| line.content_start == caret) {
        return deletion(line.start, line.content_start);
    }
    let above = lines.iter().find(|line| line.end.saturating_add(1) == caret && is_empty_line(line))?;
    if lines.iter().any(|line| line.start == caret) {
        return None;
    }
    deletion(above.start, caret)
}

pub fn plan_blockquote_forward_delete(
    text: &Wide,
    lines: &[BlockquoteLine],
    caret: i32,
    parser_flags: u32,
) -> Option<BlockquoteEdit> {
    if !is_newline(text.at(caret)) || is_inside_code_block(&scan_allowed_code_blocks(text, parser_flags), caret) {
        return None;
    }
    let below = lines.iter().find(|line| line.start == caret + 1);
    if let Some(below) = below.filter(|_| caret > 0 && !is_newline(text.at(caret - 1))) {
        return deletion(caret, below.content_start);
    }
    let line = lines.iter().find(|line| line.end == caret && is_empty_line(line))?;
    deletion(line.start, caret + 1)
}

pub fn plan_blockquote_content_start_delete(
    text: &Wide,
    lines: &[BlockquoteLine],
    atoms: &[SourceRange],
    caret: i32,
    unit: BlockquoteDeleteUnit,
) -> Option<BlockquoteEdit> {
    let line = lines.iter().find(|line| line.content_start == caret && caret < line.end)?;
    if unit == BlockquoteDeleteUnit::Line {
        return deletion(caret, line.end);
    }
    if let Some(atom) = atoms.iter().find(|atom| atom.start == caret) {
        return deletion(caret, atom.end);
    }
    let content = text.head(line.end);
    if unit == BlockquoteDeleteUnit::Word {
        let end = word_end(content.units(), caret);
        return deletion(caret, if end == caret { line.end } else { end });
    }
    let end = grapheme_end(content.units(), caret);
    if end.saturating_sub(caret) > 1 && !is_whole_grapheme(content.slice(caret, end).units()) {
        return deletion(end - 1, end);
    }
    deletion(caret, end)
}

pub fn is_inside_blockquote_content(lines: &[BlockquoteLine], offset: i32) -> bool {
    lines.iter().any(|line| line.content_start <= offset && offset <= line.end)
}

pub fn plan_blockquote_drop_caret(start: i32, end: i32, dropped: i32) -> Option<i32> {
    if dropped > start && dropped < end {
        return None;
    }
    Some(if dropped <= start { dropped } else { dropped.saturating_sub(end.saturating_sub(start)) })
}

fn resolve_blockquote_caret(lines: &[BlockquoteLine], caret: i32) -> i32 {
    let line = lines.iter().find(|line| line.start <= caret && caret < line.content_start);
    line.map_or(caret, |line| line.content_start)
}

pub fn resolve_blockquote_selection(lines: &[BlockquoteLine], anchor: i32, focus: i32) -> BlockquoteSelection {
    let range_start = (anchor != focus).then(|| anchor.min(focus));
    let resolve = |offset: i32| {
        if range_start == Some(offset) && lines.iter().any(|line| line.start == offset) {
            offset
        } else {
            resolve_blockquote_caret(lines, offset)
        }
    };
    BlockquoteSelection { anchor: resolve(anchor), focus: resolve(focus) }
}

pub fn blockquote_content_range(lines: &[BlockquoteLine], start: i32, end: i32) -> SourceRange {
    SourceRange {
        start: resolve_blockquote_caret(lines, start.min(end)),
        end: resolve_blockquote_caret(lines, start.max(end)),
    }
}

pub fn plan_blockquote_move(lines: &[BlockquoteLine], offset: i32, is_backward: bool) -> Option<i32> {
    if !is_backward {
        let below = lines.iter().find(|line| offset.checked_add(1) == Some(line.start))?;
        return Some(below.content_start);
    }
    let line = lines.iter().find(|line| line.content_start == offset)?;
    Some(if line.start > 0 { line.start - 1 } else { line.content_start })
}

pub fn plan_blockquote_line_down(lines: &[BlockquoteLine], offset: i32, text_length: i32) -> Option<i32> {
    let line = lines.iter().find(|line| line.content_start == offset && is_empty_line(line))?;
    if line.end >= text_length {
        return None;
    }
    let below = lines.iter().find(|below| is_directly_above(line, below));
    Some(below.map_or(line.end + 1, |below| below.content_start))
}

pub fn drop_trailing_empty_blockquote_lines(content: &Wide, parser_flags: u32) -> Wide {
    let blocks = scan_allowed_code_blocks(content, parser_flags);
    let mut end = content.len();
    while end > 0 {
        let line_start = content.rfind("\n", end - 1).map_or(0, |at| at + 1);
        if !is_droppable_trailing_line(&content.slice(line_start, end)) || is_inside_code_block(&blocks, line_start) {
            break;
        }
        end = (line_start - 1).max(0);
    }
    content.head(end)
}
