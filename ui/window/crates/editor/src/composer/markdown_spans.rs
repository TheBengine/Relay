// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/markdownSpans.ts

use super::markdown_paint::PaintContext;
use super::parser::{parse_with_spans, Lru, Node, ParserFlags};
use super::silent_message_prefix::parse_silent_message_prefix;
use crate::core::wide::{Wide, WideBuf};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

pub type MarkdownHlFormat = u32;

/// The bits of a `MarkdownHlFormat`.
pub struct MarkdownHl;
impl MarkdownHl {
    pub const NONE: u32 = 0;
    pub const BOLD: u32 = 1 << 0;
    pub const ITALIC: u32 = 1 << 1;
    pub const UNDERLINE: u32 = 1 << 2;
    pub const STRIKE: u32 = 1 << 3;
    pub const SPOILER: u32 = 1 << 4;
    pub const CODE: u32 = 1 << 5;
    pub const HEADING: u32 = 1 << 6;
    pub const BLOCKQUOTE: u32 = 1 << 7;
    pub const SUBTEXT: u32 = 1 << 8;
    pub const LINK: u32 = 1 << 9;
    pub const CODE_BLOCK: u32 = 1 << 10;
    pub const SILENT: u32 = 1 << 11;
    pub const BLOCKQUOTE_MARKER: u32 = 1 << 12;
}

named! {
    pub enum MarkdownRole {
        Marker = "marker",
        Content = "content",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkdownSpan {
    pub start: i32,
    pub end: i32,
    pub role: MarkdownRole,
    pub format: MarkdownHlFormat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceRange {
    pub start: i32,
    pub end: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkdownCodeBlock {
    pub start: i32,
    pub body_start: i32,
    pub content_start: i32,
    pub content_end: i32,
    pub end: i32,
}

/// `node` is a mention, an emoji or a timestamp.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkdownToken {
    pub start: i32,
    pub end: i32,
    pub node: Node,
}

#[derive(Clone, Debug)]
pub struct ComposerMarkdownAnalysis {
    pub nodes: Rc<[Node]>,
    pub spans: Rc<[MarkdownSpan]>,
    pub code_blocks: Rc<[MarkdownCodeBlock]>,
    pub links: Rc<[SourceRange]>,
    pub tokens: Rc<[MarkdownToken]>,
    pub text_ranges: Rc<[SourceRange]>,
    pub escapes: Rc<HashSet<i32>>,
}

pub const DEFAULT_COMPOSER_MARKDOWN_FLAGS: u32 = ParserFlags::ALLOW_SPOILERS
    | ParserFlags::ALLOW_HEADINGS
    | ParserFlags::ALLOW_CODE_BLOCKS
    | ParserFlags::ALLOW_BLOCKQUOTES
    | ParserFlags::ALLOW_MULTILINE_BLOCKQUOTES
    | ParserFlags::ALLOW_SUBTEXT
    | ParserFlags::ALLOW_LISTS
    | ParserFlags::ALLOW_MASKED_LINKS
    | ParserFlags::ALLOW_AUTOLINKS
    | ParserFlags::ALLOW_USER_MENTIONS
    | ParserFlags::ALLOW_ROLE_MENTIONS
    | ParserFlags::ALLOW_CHANNEL_MENTIONS
    | ParserFlags::ALLOW_EVERYONE_MENTIONS
    | ParserFlags::ALLOW_COMMAND_MENTIONS
    | ParserFlags::ALLOW_GUILD_NAVIGATIONS
    | ParserFlags::ALLOW_TABLES
    | ParserFlags::ALLOW_ALERTS;

const ANALYSIS_CACHE_CAPACITY: usize = 32;
pub(super) const BACKTICK: u16 = b'`' as u16;
const NEWLINE: u16 = b'\n' as u16;

pub fn analyze_composer_markdown(source: &Wide, parser_flags: u32) -> Rc<ComposerMarkdownAnalysis> {
    thread_local! {
        static ANALYSES: RefCell<Lru<(u32, Wide), Rc<ComposerMarkdownAnalysis>>> = RefCell::default();
    }
    if source.is_empty() {
        return Rc::new(build_analysis(source, Vec::new()));
    }
    let key = (parser_flags & DEFAULT_COMPOSER_MARKDOWN_FLAGS, source.clone());
    if let Some(known) = ANALYSES.with(|known| known.borrow_mut().get(&key).cloned()) {
        return known;
    }
    let analysis = Rc::new(build_analysis(source, parse_with_spans(source, key.0)));
    ANALYSES.with(|known| {
        let mut known = known.borrow_mut();
        if known.len() >= ANALYSIS_CACHE_CAPACITY {
            known.pop_oldest();
        }
        known.set(key, analysis.clone());
    });
    analysis
}

fn build_analysis(source: &Wide, nodes: Vec<Node>) -> ComposerMarkdownAnalysis {
    let mut paint = PaintContext::new(source);
    paint.walk(&nodes.iter().collect::<Vec<_>>(), MarkdownHl::NONE, 0, source.len());
    ComposerMarkdownAnalysis {
        spans: paint.collect_spans().into(),
        code_blocks: paint.code_blocks.into(),
        links: paint.links.into(),
        tokens: paint.tokens.into(),
        text_ranges: merge_ranges(paint.text_ranges).into(),
        escapes: paint.escapes.into(),
        nodes: nodes.into(),
    }
}

pub fn compute_markdown_highlight_spans(source: &Wide, parser_flags: u32) -> Rc<[MarkdownSpan]> {
    analyze_composer_markdown(source, parser_flags).spans.clone()
}

pub fn find_markdown_code_blocks(source: &Wide, parser_flags: u32) -> Rc<[MarkdownCodeBlock]> {
    analyze_composer_markdown(source, parser_flags).code_blocks.clone()
}

pub fn is_covered_by_code(spans: &[MarkdownSpan], start: i32, end: i32) -> bool {
    spans.iter().any(|span| {
        span.role == MarkdownRole::Content
            && (span.format & MarkdownHl::CODE) != 0
            && span.start <= start
            && span.end >= end
    })
}

pub fn is_inside_range(ranges: &[SourceRange], index: i32) -> bool {
    ranges.iter().any(|range| index >= range.start && index < range.end)
}

pub fn longest_backtick_run(text: &Wide) -> i32 {
    let mut longest = 0;
    let mut run = 0;
    for unit in text.units() {
        run = if *unit == BACKTICK { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    longest
}

pub fn close_open_code_fence(source: &Wide) -> Wide {
    let mut closed = WideBuf::default();
    closed.push(source);
    closed.push_str("\n");
    closed.push_str(&"`".repeat(longest_backtick_run(source).max(3) as usize));
    closed.done()
}

pub fn is_inside_markdown_code(source: &Wide, start: i32, end: i32, parser_flags: u32) -> bool {
    if !source.units().contains(&BACKTICK) {
        return false;
    }
    let is_code = |source: &Wide| {
        is_covered_by_code(&compute_markdown_highlight_spans(source, parser_flags), start, end)
    };
    if is_code(&close_open_code_fence(source)) {
        return true;
    }
    let line_start = source.rfind("\n", start.saturating_sub(1)).map_or(0, |at| at + 1);
    source.slice(line_start, start).units().contains(&BACKTICK) && is_code(&source.head(end).concat(&"`".into()))
}

pub fn split_spans_by_line(spans: &[MarkdownSpan], line_sources: &[Wide]) -> Vec<Vec<MarkdownSpan>> {
    let mut result = Vec::with_capacity(line_sources.len());
    let mut first = 0;
    let mut line_start = 0;
    for line_source in line_sources {
        let line_end = line_start + line_source.len();
        while first < spans.len() && spans[first].end <= line_start {
            first += 1;
        }
        let in_line = spans[first..].iter().take_while(|span| span.start < line_end).filter_map(|span| {
            let start = span.start.max(line_start) - line_start;
            let end = span.end.min(line_end) - line_start;
            (end > start).then_some(MarkdownSpan { start, end, ..*span })
        });
        result.push(in_line.collect());
        line_start = line_end + 1;
    }
    result
}

pub fn mark_silent_message_prefix(spans: &Rc<[MarkdownSpan]>, source: &Wide) -> Rc<[MarkdownSpan]> {
    let Some(prefix) = parse_silent_message_prefix(source) else { return spans.clone() };
    let pieces = spans.iter().flat_map(|span| {
        let token_start = prefix.token_start.max(span.start).min(span.end);
        let token_end = prefix.token_end.max(span.start).min(span.end);
        let format = span.format | MarkdownHl::SILENT;
        [
            MarkdownSpan { end: token_start, ..*span },
            MarkdownSpan { start: token_start, end: token_end, format, ..*span },
            MarkdownSpan { start: token_end, ..*span },
        ]
    });
    coalesce(pieces).into()
}

fn merge_ranges(mut ranges: Vec<SourceRange>) -> Vec<SourceRange> {
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<SourceRange> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

fn coalesce(spans: impl Iterator<Item = MarkdownSpan>) -> Vec<MarkdownSpan> {
    let mut out: Vec<MarkdownSpan> = Vec::new();
    for span in spans.filter(|span| span.end > span.start) {
        match out.last_mut() {
            Some(last) if last.role == span.role && last.format == span.format && last.end == span.start => {
                last.end = span.end;
            }
            _ => out.push(span),
        }
    }
    out
}

pub(super) fn is_newline(unit: Option<u16>) -> bool {
    unit == Some(NEWLINE)
}
