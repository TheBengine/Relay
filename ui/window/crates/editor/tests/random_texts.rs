// SPDX-License-Identifier: AGPL-3.0-or-later

//! Nothing that is typed or pasted in the message field may stop the window.

use base::random_text::survives;
use editor::composer::blockquote_lines::*;
use editor::composer::code_block_indent::{find_code_block_bodies, has_visible_content, is_offset_inside_code_block};
use editor::composer::code_block_wrap::plan_code_block_wrap;
use editor::composer::composer_typeahead_trigger::build_composer_menu_match;
use editor::composer::markdown_spans::*;
use editor::composer::silent_message_prefix::parse_silent_message_prefix;
use editor::composer::slash_command_utils::{detect_autocomplete_trigger, is_emoji_reaction_shorthand};
use editor::composer::special_mentions::{find_typed_special_mentions, has_open_code_before};
use editor::composer::typed_emoji_match::{find_typed_emoji_shortcodes, read_typed_emoji_source};
use editor::core::wide::Wide;
use markdown_ast::{flags_for, MarkdownContext};

const PIECES: &[&str] = &[
    "*", "**", "_", "__", "~~", "||", "`", "``", "```", "```js\n", "\n```", "\n", "\n\n", "> ", ">>> ", ">", "\n> ", "\n>>> ", "- ", "1. ", "# ", "-# ", "\\", "[a](https://example.com)", "[", "](", "https://example.com/(a)", "<https://a.b>",
    "<@1>", "<#1>", "<:a:1>", "<t:0:R>", "@everyone", "@here", "@", "#", ":", ":smile:", "::skin-tone-2:", "+:tada:", "/", "/tim", "@silent ", "| a |\n|---|\n", "    ", "\t", "word",
];

#[test]
fn any_message_text() {
    let flags = flags_for(MarkdownContext::StandardWithJumbo);
    survives(3_000, PIECES, 14, |text, random| {
        let text = Wide::from(text);
        let mut place = || random.below(text.len() as usize + 1) as i32;
        let (one, other) = (place(), place());
        let (start, end) = (one.min(other), one.max(other));
        let spans = compute_markdown_highlight_spans(&text, flags);
        analyze_composer_markdown(&text, flags);
        close_open_code_fence(&text);
        longest_backtick_run(&text);
        is_inside_markdown_code(&text, start, end, flags);
        split_spans_by_line(&spans, &text.split('\n'));
        mark_silent_message_prefix(&spans, &text);
        parse_silent_message_prefix(&text);
        find_code_block_bodies(&text, flags);
        has_visible_content(&text);
        is_offset_inside_code_block(&text, one);
        plan_code_block_wrap(&text, start, end);
        is_emoji_reaction_shorthand(&text);
        // The caret may stand inside of an emoji.
        let before = text.slice(0, one);
        detect_autocomplete_trigger(&before);
        build_composer_menu_match(&text, &before);
        has_open_code_before(&text, one);
        find_typed_special_mentions(&text, Some(one));
        find_typed_emoji_shortcodes(&read_typed_emoji_source(&text, flags));
        drop_trailing_empty_blockquote_lines(&text, flags);
        let ends = find_blockquote_markers(&text, &spans, flags, None).marker_ends;
        let mut at = 0;
        let lines: Vec<BlockquoteLine> = text.split('\n').iter().zip(ends).map(|(line, marker)| {
            let start = at;
            at += line.len() + 1;
            BlockquoteLine { start, content_start: start + marker, end: start + line.len() }
        }).collect();
        plan_blockquote_line_break(&text, &lines, one, flags);
        plan_blockquote_backspace(&text, &lines, one, flags);
        plan_blockquote_forward_delete(&text, &lines, one, flags);
        plan_blockquote_drop_caret(start, end, one);
        resolve_blockquote_selection(&lines, one, other);
        blockquote_content_range(&lines, start, end);
        plan_blockquote_move(&lines, one, start == one);
        plan_blockquote_line_down(&lines, one, text.len());
    });
}
