// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/codeBlockWrap.ts

use super::code_block_indent::has_visible_content;
use super::markdown_spans::{
    find_markdown_code_blocks, is_newline, longest_backtick_run, MarkdownCodeBlock, DEFAULT_COMPOSER_MARKDOWN_FLAGS,
};
use crate::core::wide::Wide;

const MIN_FENCE_LENGTH: i32 = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeBlockWrapEdit {
    pub start: i32,
    pub end: i32,
    pub text: Wide,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeBlockWrapPlan {
    pub wrapped: bool,
    pub opening: CodeBlockWrapEdit,
    pub closing: CodeBlockWrapEdit,
    pub selection_start: i32,
    pub selection_end: i32,
}

struct FencedBlock {
    start: i32,
    content_start: i32,
    content_end: i32,
    end: i32,
}

fn is_line_start(text: &Wide, offset: i32) -> bool {
    offset == 0 || is_newline(text.at(offset.saturating_sub(1)))
}

fn is_line_end(text: &Wide, offset: i32) -> bool {
    offset == text.len() || is_newline(text.at(offset))
}

fn closing_line_end(text: &Wide, offset: i32) -> Option<i32> {
    let mut end = offset;
    while matches!(text.at(end), Some(0x20 | 0x09 | 0x0d)) {
        end += 1;
    }
    is_line_end(text, end).then_some(end)
}

fn is_inside_block(blocks: &[MarkdownCodeBlock], offset: i32) -> bool {
    blocks.iter().any(|block| block.body_start <= offset && offset <= block.content_end)
}

fn fenced_block(text: &Wide, block: &MarkdownCodeBlock) -> Option<FencedBlock> {
    let end = closing_line_end(text, block.end)?;
    let is_fenced = is_line_start(text, block.start)
        && block.content_start > block.body_start
        && block.content_end > block.content_start
        && is_newline(text.at(block.content_end - 1));
    is_fenced.then_some(FencedBlock {
        start: block.start,
        content_start: block.content_start,
        content_end: block.content_end - 1,
        end,
    })
}

fn fence_for(content: &Wide) -> String {
    "`".repeat((longest_backtick_run(content) + 1).max(MIN_FENCE_LENGTH) as usize)
}

pub fn plan_code_block_wrap(text: &Wide, start: i32, end: i32) -> Option<CodeBlockWrapPlan> {
    let mut content_start = start;
    while content_start < end && is_newline(text.at(content_start)) {
        content_start += 1;
    }
    let mut content_end = end;
    while content_end > content_start && is_newline(text.at(content_end - 1)) {
        content_end -= 1;
    }
    if content_start == content_end {
        return None;
    }
    let blocks = find_markdown_code_blocks(text, DEFAULT_COMPOSER_MARKDOWN_FLAGS);
    let wrapped = blocks.iter().filter_map(|block| fenced_block(text, block)).find(|block| {
        (block.content_start == content_start && block.content_end == content_end)
            || (block.start == content_start && block.end == content_end)
    });
    if let Some(block) = wrapped {
        return Some(CodeBlockWrapPlan {
            wrapped: true,
            opening: CodeBlockWrapEdit { start: block.start, end: block.content_start, text: Wide::default() },
            closing: CodeBlockWrapEdit { start: block.content_end, end: block.end, text: Wide::default() },
            selection_start: block.start,
            selection_end: block.start + block.content_end - block.content_start,
        });
    }
    let content = text.slice(content_start, content_end);
    if !text.slice(start, end).has("\n")
        || !has_visible_content(&content)
        || is_inside_block(&blocks, content_start)
        || is_inside_block(&blocks, content_end)
    {
        return None;
    }
    let fence = fence_for(&content);
    let opening = Wide::from(format!("{}{fence}\n", if is_line_start(text, content_start) { "" } else { "\n" }));
    let closing = Wide::from(format!("\n{fence}{}", if is_line_end(text, content_end) { "" } else { "\n" }));
    let length = opening.len();
    Some(CodeBlockWrapPlan {
        wrapped: false,
        opening: CodeBlockWrapEdit { start: content_start, end: content_start, text: opening },
        closing: CodeBlockWrapEdit { start: content_end, end: content_end, text: closing },
        selection_start: content_start.saturating_add(length),
        selection_end: content_end.saturating_add(length),
    })
}
