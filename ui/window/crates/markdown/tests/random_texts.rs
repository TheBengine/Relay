// SPDX-License-Identifier: AGPL-3.0-or-later

//! No message may stop the window, whatever is in it: it would do so for everybody in the channel.

use base::random_text::survives;
use base::Id;
use markdown::text::ansi::convert_ansi_to_html;
use markdown::text::jumbo::{exceeds_emoji_count, should_render_as_jumbo_emojis};
use markdown::text::message_copy_text::{build_message_content_copy_text, CopyContext};
use markdown::text::plaintext::{normalise_url_for_comparison, parse_and_render_to_plaintext, PlaintextOptions};
use markdown::text::refs::parse_message_markdown_refs;
use markdown_ast::{flags_for, parse, MarkdownContext};

const PIECES: &[&str] = &[
    "*", "**", "***", "_", "__", "~~", "||", "`", "``", "```", "```js\n", "```ansi\n", "\n```", "> ", ">>> ", "# ", "## ", "### ", "-# ", "- ", "* ", "  - ", "1. ", "99999999999999999999. ",
    "| a | b |\n", "|---|:-:|\n", "|", "\\", "\\|", "[", "](", ")", "[a](https://example.com)", "[a](<https://example.com/(>)", "https://example.com/a_(b)?c=d#e", "http://", "<https://example.com>", "mailto:a@b.c", "<a@b.c>", "+4512345678", "<+4512345678>",
    "<@1585415395538370560>", "<@!1>", "<@&1>", "<#1>", "<:a:1>", "<a:ab:1585415395538370560>", "</a b:1>", "<id:customize>", "<t:0>", "<t:1585415395:R>", "<t:99999999999999999999:F>", "<t:-1:d>", "<t:8640000000001:f>", "<", ">", "@everyone", "@here",
    ":smile:", "::skin-tone-3:", ":)", ":", "> [!NOTE]\n", "&amp;", "\u{1b}[31m", "\u{1b}[38;2;1;2;3m", "\u{1b}[38;5;", "\u{1b}[", "\u{9b}0m", "\u{1b}]", "    ", "word", "\n\n",
];

fn read(text: &str) {
    let flags = flags_for(MarkdownContext::StandardWithJumbo);
    let nodes = parse(text, flags);
    parse_message_markdown_refs(text);
    convert_ansi_to_html(text);
    should_render_as_jumbo_emojis(&nodes);
    exceeds_emoji_count(&nodes, 1);
    normalise_url_for_comparison(text);
    let options = PlaintextOptions { resolve_from_stores: false, ..PlaintextOptions::default() };
    for preserve_markdown in [false, true] {
        for hide_spoilers in [false, true] {
            parse_and_render_to_plaintext(text, flags, &PlaintextOptions { preserve_markdown, hide_spoilers, include_link_urls: true, ..options.clone() });
        }
    }
    let _ = (build_message_content_copy_text as fn(&_, &_) -> _, CopyContext { channel_id: Id(1), mention_channels: None, include_embeds: false });
}

#[test]
fn short_texts() {
    survives(3_000, PIECES, 14, |text, _| read(text));
}

#[test]
fn long_texts() {
    survives(60, PIECES, 700, |text, _| read(text));
}

/// The stack of the window is 1 MB.
#[test]
fn the_same_piece_many_times() {
    let deep = || {
        survives(PIECES.len() as u64 * 4, &["a"], 1, |_, random| {
            let (one, other) = (PIECES[random.below(PIECES.len())], PIECES[random.below(PIECES.len())]);
            let half = 2000 / (one.len() + other.len()) + 1;
            read(&format!("{one}{other}").repeat(half));
            read(&format!("{}{}", one.repeat(half), other.repeat(half)));
        });
    };
    std::thread::Builder::new().stack_size(1 << 20).spawn(deep).unwrap().join().unwrap();
}
