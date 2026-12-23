// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/markdownSpans.ts

//! Walks the tree of a text and gives every unit of it a role and a format.
//!
//! The source also reads an inner range out of `span`, when that has four numbers. The parser
//! writes it beside `span`, as `inner`, so a node never has one there; it is left out here too.

use super::markdown_spans::{
    is_newline, MarkdownCodeBlock, MarkdownHl, MarkdownHlFormat, MarkdownRole, MarkdownSpan, MarkdownToken,
    SourceRange, BACKTICK,
};
use super::parser::{child_nodes, EmojiKind, Node};
use crate::core::wide::Wide;
use std::collections::HashSet;

const BACKSLASH: Option<u16> = Some(b'\\' as u16);
const SPACE: Option<u16> = Some(b' ' as u16);
const TAB: Option<u16> = Some(b'\t' as u16);
const QUOTE: Option<u16> = Some(b'>' as u16);

pub struct PaintContext<'a> {
    source: &'a Wide,
    roles: Vec<MarkdownRole>,
    formats: Vec<MarkdownHlFormat>,
    covered: Vec<bool>,
    pub code_blocks: Vec<MarkdownCodeBlock>,
    pub links: Vec<SourceRange>,
    pub tokens: Vec<MarkdownToken>,
    pub text_ranges: Vec<SourceRange>,
    pub escapes: HashSet<i32>,
}

fn wrapper_bit(node: &Node) -> MarkdownHlFormat {
    match node {
        Node::Strong { .. } => MarkdownHl::BOLD,
        Node::Emphasis { .. } => MarkdownHl::ITALIC,
        Node::Underline { .. } => MarkdownHl::UNDERLINE,
        Node::Strikethrough { .. } => MarkdownHl::STRIKE,
        Node::Spoiler { .. } => MarkdownHl::SPOILER,
        _ => MarkdownHl::NONE,
    }
}

fn node_child_format(node: &Node, format: MarkdownHlFormat) -> MarkdownHlFormat {
    match node {
        Node::Blockquote { .. } | Node::Alert { .. } => format | MarkdownHl::BLOCKQUOTE,
        Node::Link { .. } => format | MarkdownHl::LINK,
        _ => format | wrapper_bit(node),
    }
}

fn is_line_whitespace(unit: Option<u16>) -> bool {
    unit == SPACE || unit == TAB || unit == Some(b'\r' as u16) || is_newline(unit)
}

fn read_node_span(node: &Node, limit: i32) -> Option<SourceRange> {
    let span = node.span()?;
    let (start, end) = (i32::try_from(span.start).ok()?, i32::try_from(span.end).ok()?);
    (end <= limit && start <= end).then_some(SourceRange { start, end })
}

fn first_span_start(node: &Node, limit: i32) -> Option<i32> {
    match read_node_span(node, limit) {
        Some(span) => Some(span.start),
        None => child_nodes(node).into_iter().find_map(|child| first_span_start(child, limit)),
    }
}

fn fill<T: Copy>(list: &mut [T], value: T, start: i32, end: i32) {
    let end = end.clamp(0, list.len() as i32);
    let start = start.clamp(0, end);
    list[start as usize..end as usize].fill(value);
}

impl<'a> PaintContext<'a> {
    pub fn new(source: &'a Wide) -> Self {
        let length = source.units().len();
        Self {
            source,
            roles: vec![MarkdownRole::Content; length],
            formats: vec![MarkdownHl::NONE; length],
            covered: vec![false; length],
            code_blocks: Vec::new(),
            links: Vec::new(),
            tokens: Vec::new(),
            text_ranges: Vec::new(),
            escapes: HashSet::new(),
        }
    }

    fn is_covered(&self, position: i32) -> bool {
        self.covered.get(position as usize).copied().unwrap_or(false)
    }

    pub fn walk(&mut self, nodes: &[&Node], format: MarkdownHlFormat, from: i32, to: i32) -> i32 {
        let length = self.source.len();
        let mut cursor = from;
        for (index, node) in nodes.iter().enumerate() {
            let next = nodes[index + 1..].iter().find_map(|next| first_span_start(next, length));
            let limit = next.map_or(to, |start| to.min(start));
            cursor = self.visit(node, format, cursor, cursor.max(limit));
        }
        cursor
    }

    fn visit(&mut self, node: &Node, format: MarkdownHlFormat, from: i32, to: i32) -> i32 {
        let Some(span) = read_node_span(node, self.source.len()) else {
            return self.visit_unspanned(node, format, from, to);
        };
        let SourceRange { start, end } = span;
        match node {
            Node::Mention { .. } | Node::Timestamp { .. } => {
                self.paint_covered(start, end, MarkdownRole::Content, format);
                self.tokens.push(MarkdownToken { start, end, node: node.clone() });
            }
            Node::Emoji { kind, .. } => {
                self.paint_covered(start, end, MarkdownRole::Content, format);
                self.tokens.push(MarkdownToken { start, end, node: node.clone() });
                if matches!(kind, EmojiKind::Standard { .. }) {
                    self.text_ranges.push(span);
                }
            }
            Node::InlineCode { .. } => self.paint_inline_code(span, format | MarkdownHl::CODE),
            Node::CodeBlock { language, .. } => {
                self.paint_code_block(span, language.is_some(), format | MarkdownHl::CODE | MarkdownHl::CODE_BLOCK);
            }
            Node::Link { text, .. } => self.paint_link(text.as_deref(), span, format),
            Node::Blockquote { .. } => self.paint_blockquote(node, span, format | MarkdownHl::BLOCKQUOTE, false),
            Node::Alert { .. } => self.paint_blockquote(node, span, format | MarkdownHl::BLOCKQUOTE, true),
            Node::Text { content } => {
                self.align_text(content, start, end, format);
            }
            _ => self.paint_wrapper(node, span, format | wrapper_bit(node)),
        }
        end
    }

    fn visit_unspanned(&mut self, node: &Node, format: MarkdownHlFormat, from: i32, to: i32) -> i32 {
        match node {
            Node::Text { content } => self.align_text(content, from, to, format),
            Node::Heading { .. } => self.walk(&child_nodes(node), format | MarkdownHl::HEADING, from, to),
            Node::Subtext { .. } => {
                let end = self.walk(&child_nodes(node), format | MarkdownHl::SUBTEXT, from, to);
                let start = self.skip_newlines(from, end);
                self.paint_uncovered_markers(start, end, format | MarkdownHl::SUBTEXT, false);
                end
            }
            Node::Table { .. } | Node::TableRow { .. } => {
                let end = self.walk(&child_nodes(node), format, from, to);
                let start = self.skip_newlines(from, end);
                self.paint_uncovered_markers(start, end, format, true);
                end
            }
            _ => self.walk(&child_nodes(node), node_child_format(node, format), from, to),
        }
    }

    fn skip_newlines(&self, from: i32, to: i32) -> i32 {
        (from..to).find(|position| !is_newline(self.source.at(*position))).unwrap_or(from.max(to))
    }

    fn paint(&mut self, start: i32, end: i32, role: MarkdownRole, format: MarkdownHlFormat) {
        fill(&mut self.roles, role, start, end);
        fill(&mut self.formats, format, start, end);
    }

    fn paint_covered(&mut self, start: i32, end: i32, role: MarkdownRole, format: MarkdownHlFormat) {
        self.paint(start, end, role, format);
        fill(&mut self.covered, true, start, end);
    }

    fn paint_uncovered_markers(
        &mut self,
        start: i32,
        end: i32,
        format: MarkdownHlFormat,
        include_whitespace: bool,
    ) {
        for position in start..end {
            let unit = self.source.at(position);
            let is_marker = !is_newline(unit) && (include_whitespace || !is_line_whitespace(unit));
            if is_marker && !self.is_covered(position) {
                self.paint(position, position + 1, MarkdownRole::Marker, format);
            }
        }
        fill(&mut self.covered, true, start, end);
    }

    fn paint_wrapper(&mut self, node: &Node, span: SourceRange, format: MarkdownHlFormat) {
        self.paint(span.start, span.end, MarkdownRole::Content, format);
        self.walk(&child_nodes(node), format, span.start, span.end);
        self.paint_uncovered_markers(span.start, span.end, format, false);
    }

    /// Lays the text of a node over the source, which may hold escapes and marks between its characters.
    fn align_text(&mut self, content: &str, from: i32, to: i32, format: MarkdownHlFormat) -> i32 {
        let source = self.source;
        let content: Vec<u16> = content.encode_utf16().collect();
        let mut position = from;
        let mut index = 0;
        let mut run_start: Option<i32> = None;
        while index < content.len() && position < to {
            let current = source.at(position);
            let expected = Some(content[index]);
            let escapes_other =
                position + 1 < to && source.at(position + 1) == expected && expected != BACKSLASH;
            let escapes_itself = expected == BACKSLASH && source.at(position + 1) == BACKSLASH;
            if current == BACKSLASH && (escapes_other || escapes_itself) {
                self.escapes.insert(position);
                run_start.get_or_insert(position);
                self.paint_covered(position, position + 1, MarkdownRole::Marker, format);
                self.paint_covered(position + 1, position + 2, MarkdownRole::Content, format);
                position += 2;
                index += 1;
            } else if current == expected || (is_line_whitespace(current) && is_line_whitespace(expected)) {
                run_start.get_or_insert(position);
                self.paint_covered(position, position + 1, MarkdownRole::Content, format);
                position += 1;
                index += 1;
            } else if current == BACKSLASH {
                self.escapes.insert(position);
                run_start.get_or_insert(position);
                self.paint_covered(position, position + 1, MarkdownRole::Marker, format);
                position += 1;
            } else if !(position..to).any(|at| source.at(at) == expected) {
                index += 1;
            } else {
                self.close_run(&mut run_start, position);
                position += 1;
            }
        }
        self.close_run(&mut run_start, position);
        position
    }

    fn close_run(&mut self, run_start: &mut Option<i32>, end: i32) {
        if let Some(start) = run_start.take().filter(|start| end > *start) {
            self.text_ranges.push(SourceRange { start, end });
        }
    }

    fn count_run_forward(&self, start: i32, limit: i32) -> i32 {
        (start..limit).take_while(|at| self.source.at(*at) == Some(BACKTICK)).count() as i32
    }

    fn count_run_backward(&self, end: i32, limit: i32) -> i32 {
        (limit..end).rev().take_while(|at| self.source.at(*at) == Some(BACKTICK)).count() as i32
    }

    fn paint_inline_code(&mut self, SourceRange { start, end }: SourceRange, format: MarkdownHlFormat) {
        self.paint_covered(start, end, MarkdownRole::Content, format);
        let opening = self.count_run_forward(start, end);
        let closing = self.count_run_backward(end, start + opening).min(opening);
        self.paint(start, start + opening, MarkdownRole::Marker, format);
        self.paint(end - closing, end, MarkdownRole::Marker, format);
    }

    fn paint_code_block(&mut self, span: SourceRange, has_language: bool, format: MarkdownHlFormat) {
        let source = self.source;
        self.paint_covered(span.start, span.end, MarkdownRole::Content, format);
        let mut fence_start = span.start;
        while fence_start < span.end && is_line_whitespace(source.at(fence_start)) {
            fence_start += 1;
        }
        let body_start = fence_start + self.count_run_forward(fence_start, span.end);
        let mut closing_end = span.end;
        while closing_end > body_start && is_line_whitespace(source.at(closing_end - 1)) {
            closing_end -= 1;
        }
        let closing = self.count_run_backward(closing_end, body_start);
        if body_start - fence_start < 3 || closing == 0 {
            return;
        }
        let content_end = closing_end - closing;
        let opening_line_end = source.find("\n", body_start).filter(|at| *at < content_end);
        let content_start = match opening_line_end {
            Some(line_end) if has_language || source.slice(body_start, line_end).trim().is_empty() => line_end + 1,
            _ => body_start,
        };
        self.paint(span.start, content_start, MarkdownRole::Marker, format);
        self.paint(content_end, closing_end, MarkdownRole::Marker, format);
        let around = format & !(MarkdownHl::CODE | MarkdownHl::CODE_BLOCK);
        self.paint(closing_end, span.end, MarkdownRole::Content, around);
        let (start, end) = (fence_start, closing_end);
        self.code_blocks.push(MarkdownCodeBlock { start, body_start, content_start, content_end, end });
    }

    fn paint_link(&mut self, text: Option<&Node>, span: SourceRange, format: MarkdownHlFormat) {
        let SourceRange { start, end } = span;
        self.links.push(span);
        if let Some(text) = text {
            self.paint(start, end, MarkdownRole::Marker, format);
            self.walk(&[text], format | MarkdownHl::LINK, start, end);
            fill(&mut self.covered, true, start, end);
            return;
        }
        self.paint_covered(start, end, MarkdownRole::Content, format | MarkdownHl::LINK);
        let in_brackets = self.source.at(start) == Some(b'<' as u16) && self.source.at(end - 1) == QUOTE;
        if in_brackets && end - start > 2 {
            self.paint(start, start + 1, MarkdownRole::Content, format);
            self.paint(end - 1, end, MarkdownRole::Content, format);
        }
    }

    fn quote_arrow_count(&self, position: i32, end: i32) -> i32 {
        if position >= end || self.is_covered(position) || self.source.at(position) != QUOTE {
            0
        } else if self.source.at(position + 1) == QUOTE && self.source.at(position + 2) == QUOTE {
            3
        } else {
            1
        }
    }

    fn paint_blockquote(&mut self, node: &Node, span: SourceRange, format: MarkdownHlFormat, alert: bool) {
        let source = self.source;
        self.paint(span.start, span.end, MarkdownRole::Content, format);
        self.walk(&child_nodes(node), format, span.start, span.end);
        let mut position = span.start;
        while position < span.end {
            if self.is_covered(position) {
                position += 1;
                continue;
            }
            if position == 0 || is_newline(source.at(position - 1)) {
                let mut quote = position;
                while quote < span.end && !self.is_covered(quote) && [SPACE, TAB].contains(&source.at(quote)) {
                    quote += 1;
                }
                let arrows = self.quote_arrow_count(quote, span.end);
                if arrows > 0 {
                    let mut marker_end = quote + arrows;
                    if marker_end < span.end && source.at(marker_end) == SPACE && !self.is_covered(marker_end) {
                        marker_end += 1;
                    }
                    let quote_bit = if alert && arrows == 3 { MarkdownHl::NONE } else { MarkdownHl::BLOCKQUOTE_MARKER };
                    self.paint(position, marker_end, MarkdownRole::Marker, format | quote_bit);
                    position = marker_end;
                    continue;
                }
            }
            if !is_line_whitespace(source.at(position)) {
                self.paint(position, position + 1, MarkdownRole::Marker, format);
            }
            position += 1;
        }
        fill(&mut self.covered, true, span.start, span.end);
    }

    pub fn collect_spans(&self) -> Vec<MarkdownSpan> {
        let mut spans: Vec<MarkdownSpan> = Vec::new();
        for (at, (role, format)) in self.roles.iter().zip(&self.formats).enumerate() {
            let (start, end) = (at as i32, at as i32 + 1);
            match spans.last_mut() {
                Some(last) if last.role == *role && last.format == *format => last.end = end,
                _ => spans.push(MarkdownSpan { start, end, role: *role, format: *format }),
            }
        }
        spans
    }
}
