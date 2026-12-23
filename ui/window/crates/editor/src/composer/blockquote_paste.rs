// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/blockquoteLines.ts

use super::blockquote_lines::{
    is_inside_blockquote_content, is_inside_code_block, quote_marker_ends, scan_allowed_code_blocks, BlockquoteLine,
    CONTINUATION, SINGLE_QUOTE_MARKER,
};
use super::markdown_spans::compute_markdown_highlight_spans;
use super::textarea_segment_manager::MentionSegment;
use crate::core::wide::{Wide, WideBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PastedText {
    pub display: Wide,
    pub segments: Vec<MentionSegment>,
}

/// One line of what is pasted.
struct PastedLine {
    start: i32,
    end: i32,
    /// Without a `\r` at its end.
    size: i32,
    /// Whether it begins with a `> ` of its own.
    is_quote: bool,
    /// Whether it gets a `> ` in front.
    gets_marker: bool,
}

impl PastedLine {
    fn of(&self, source: &Wide) -> Wide {
        source.slice(self.start, self.start + self.size)
    }

    fn line_break(&self) -> &'static str {
        if self.gets_marker {
            CONTINUATION
        } else {
            "\n"
        }
    }
}

/// The pasted text with `x` for everything that is a mention or an emoji.
fn scan_text(pasted: &PastedText) -> Wide {
    let mut scan = pasted.display.clone();
    for segment in &pasted.segments {
        let hidden = "x".repeat(segment.end.saturating_sub(segment.start).max(0) as usize);
        let mut next = WideBuf::default();
        next.push(&scan.head(segment.start));
        next.push_str(&hidden);
        next.push(&scan.tail(segment.end));
        scan = next.done();
    }
    scan
}

fn pasted_lines(display: &Wide, scan: &Wide, parser_flags: u32) -> (Vec<PastedLine>, i32) {
    let quote_ends = quote_marker_ends(&compute_markdown_highlight_spans(scan, parser_flags));
    let mut start = 0;
    let mut first_prefix = 0;
    let lines = display.split('\n').into_iter().map(|line| {
        let end = start + line.len();
        let size = if end < display.len() && line.ends_with("\r") { line.len() - 1 } else { line.len() };
        let marker_end = quote_ends
            .get(&start)
            .filter(|end| scan.slice(start, **end).trim_start().starts_with(SINGLE_QUOTE_MARKER));
        let prefix = marker_end.map_or(0, |end| (end - start).min(size));
        if start == 0 {
            first_prefix = prefix;
        }
        let line = PastedLine { start, end, size, is_quote: prefix > 0, gets_marker: false };
        start = end + 1;
        line
    });
    (lines.collect(), first_prefix)
}

pub fn plan_blockquote_paste(
    text: &Wide,
    lines: &[BlockquoteLine],
    start: i32,
    end: i32,
    pasted: &PastedText,
    parser_flags: u32,
) -> PastedText {
    let scan = scan_text(pasted);
    let (mut parts, first_prefix) = pasted_lines(&pasted.display, &scan, parser_flags);
    if let Some(first) = parts.first_mut().filter(|_| lines.iter().any(|line| line.content_start == start)) {
        first.start += first_prefix;
        first.size -= first_prefix;
    }
    if is_inside_blockquote_content(lines, start) {
        for part in parts.iter_mut().skip(1) {
            part.gets_marker = !part.is_quote;
        }
        stop_inside_code(&mut parts, text, start, end, &scan, parser_flags);
    }
    let mut display = WideBuf::default();
    let mut segments = Vec::with_capacity(pasted.segments.len());
    let mut waiting = pasted.segments.iter().peekable();
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            display.push_str(part.line_break());
        }
        let shift = display.len() - part.start;
        while let Some(segment) = waiting.next_if(|segment| segment.start < part.end) {
            segments.push(segment.moved(shift));
        }
        display.push(&part.of(&pasted.display));
    }
    PastedText { display: display.done(), segments }
}

/// Lines get no `> ` any more once a line break between them falls into a code block.
fn stop_inside_code(parts: &mut [PastedLine], text: &Wide, start: i32, end: i32, scan: &Wide, parser_flags: u32) {
    let mut breaks = Vec::with_capacity(parts.len());
    let mut merged = WideBuf::default();
    merged.push(&text.head(start));
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            breaks.push(merged.len());
            merged.push_str(part.line_break());
        }
        merged.push(&part.of(scan));
    }
    merged.push(&text.tail(end));
    let blocks = scan_allowed_code_blocks(&merged.done(), parser_flags);
    if let Some(stop) = breaks.iter().position(|offset| is_inside_code_block(&blocks, *offset)) {
        parts.iter_mut().skip(stop + 1).for_each(|part| part.gets_marker = false);
    }
}
