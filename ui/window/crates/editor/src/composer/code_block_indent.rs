// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/codeBlockIndent.ts

use super::cut::code_at;
use super::markdown_spans::{
    close_open_code_fence, compute_markdown_highlight_spans, find_markdown_code_blocks, is_newline, MarkdownHl,
    MarkdownRole, BACKTICK, DEFAULT_COMPOSER_MARKDOWN_FLAGS,
};
use crate::core::wide::Wide;

const INDENT: &str = "\t";
const INDENT_LENGTH: i32 = 1;
const SPACE_INDENT_WIDTH: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeIndentEdit {
    pub start: i32,
    pub end: i32,
    pub text: Wide,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeIndentPlan {
    pub edits: Vec<CodeIndentEdit>,
    pub selection_start: i32,
    pub selection_end: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeBlockBody {
    pub start: i32,
    pub end: i32,
}

struct PhysicalLine {
    start: i32,
    end: i32,
    content_start: i32,
    text: Wide,
    is_code_content: bool,
}

/// Whether something is left when `/^[ \t\r]+/` is gone.
fn has_more_than_space(text: &Wide) -> bool {
    text.units().iter().any(|unit| !matches!(*unit, 0x20 | 0x09 | 0x0d))
}

fn is_invisible(code: u32) -> bool {
    char::from_u32(code).is_some_and(char::is_whitespace)
        || matches!(
            code,
            0 | 0xad | 0x34f | 0x61c | 0x115f | 0x1160 | 0x17b4 | 0x17b5 | 0x180e | 0x200b..=0x200f | 0x202a..=0x202e
                | 0x2060..=0x2069 | 0x2800 | 0x3164 | 0xfe00..=0xfe0f | 0xfeff | 0xffa0 | 0xe0100..=0xe01ef
        )
}

pub fn has_visible_content(text: &Wide) -> bool {
    let mut at = 0;
    while let Some((code, width)) = code_at(text.units(), at) {
        if !is_invisible(code) {
            return true;
        }
        at += width;
    }
    false
}

pub fn find_code_block_bodies(text: &Wide, parser_flags: u32) -> Vec<CodeBlockBody> {
    let blocks = find_markdown_code_blocks(text, parser_flags);
    let mut bodies: Vec<CodeBlockBody> =
        blocks.iter().map(|block| CodeBlockBody { start: block.body_start, end: block.content_end }).collect();
    if text.units().contains(&BACKTICK) {
        let closed = find_markdown_code_blocks(&close_open_code_fence(text), parser_flags);
        let open = closed.iter().filter(|block| block.content_end > text.len());
        bodies.extend(open.map(|block| CodeBlockBody { start: block.body_start, end: text.len() }));
    }
    bodies
}

pub fn is_offset_inside_code_block(text: &Wide, offset: i32) -> bool {
    find_code_block_bodies(text, DEFAULT_COMPOSER_MARKDOWN_FLAGS)
        .iter()
        .any(|body| body.start <= offset && offset <= body.end)
}

fn quote_content_starts(text: &Wide) -> Vec<i32> {
    compute_markdown_highlight_spans(text, DEFAULT_COMPOSER_MARKDOWN_FLAGS)
        .iter()
        .filter(|span| {
            span.role == MarkdownRole::Marker
                && (span.format & MarkdownHl::BLOCKQUOTE_MARKER) != 0
                && (span.start == 0 || is_newline(text.at(span.start - 1)))
        })
        .map(|span| span.end)
        .collect()
}

fn scan_lines(text: &Wide) -> Vec<PhysicalLine> {
    let bodies = find_code_block_bodies(text, DEFAULT_COMPOSER_MARKDOWN_FLAGS);
    let quote_starts = quote_content_starts(text);
    let mut start = 0;
    let lines = text.split('\n').into_iter().map(|content| {
        let end = start + content.len();
        let content_start = quote_starts
            .iter()
            .fold(start, |current, offset| if current <= *offset && *offset <= end { *offset } else { current });
        let is_code_content = bodies.iter().any(|body| {
            content_start >= body.start
                && (end <= body.end || has_more_than_space(&text.slice(content_start, body.end)))
        });
        let line = PhysicalLine { start, end, content_start, text: text.slice(content_start, end), is_code_content };
        start = end + 1;
        line
    });
    lines.collect()
}

fn line_at(lines: &[PhysicalLine], offset: i32) -> usize {
    lines.iter().position(|line| offset >= line.start && offset <= line.end).unwrap_or(lines.len().saturating_sub(1))
}

pub fn analyze_code_indent(
    text: &Wide,
    selection_start: i32,
    selection_end: i32,
    unindent: bool,
) -> Option<CodeIndentPlan> {
    let lines = scan_lines(text);
    let start_line = line_at(&lines, selection_start);
    let mut end_line = line_at(&lines, selection_end);
    if selection_end > selection_start && end_line > 0 && selection_end == lines.get(end_line)?.start {
        end_line -= 1;
    }
    let selected = lines.get(start_line..=end_line).unwrap_or_default();
    if !selected.iter().all(|line| line.is_code_content) {
        return None;
    }
    if !unindent && selection_start == selection_end {
        return Some(CodeIndentPlan {
            edits: vec![CodeIndentEdit { start: selection_start, end: selection_start, text: INDENT.into() }],
            selection_start: selection_start.saturating_add(INDENT_LENGTH),
            selection_end: selection_start.saturating_add(INDENT_LENGTH),
        });
    }
    let range_start = selection_start.max(lines.get(start_line)?.content_start);
    let range_end = range_start.max(selection_end);
    let mut edits = Vec::new();
    let mut start_delta = 0;
    let mut end_delta = 0;
    for line in selected {
        let start = line.content_start;
        if !unindent {
            edits.push(CodeIndentEdit { start, end: start, text: INDENT.into() });
            start_delta += if start <= range_start { INDENT_LENGTH } else { 0 };
            end_delta += if start <= range_end { INDENT_LENGTH } else { 0 };
            continue;
        }
        let removed = if line.text.starts_with(INDENT) {
            1
        } else {
            line.text.units().iter().take(SPACE_INDENT_WIDTH).take_while(|unit| **unit == 0x20).count() as i32
        };
        if removed > 0 {
            edits.push(CodeIndentEdit { start, end: start + removed, text: Wide::default() });
            start_delta -= removed.min((range_start - start).max(0));
            end_delta -= removed.min((range_end - start).max(0));
        }
    }
    if edits.is_empty() {
        return None;
    }
    Some(CodeIndentPlan {
        edits,
        selection_start: range_start.saturating_add(start_delta).max(0),
        selection_end: range_end.saturating_add(end_delta).max(0),
    })
}
