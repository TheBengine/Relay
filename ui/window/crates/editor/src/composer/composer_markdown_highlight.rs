// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerMarkdownHighlight.ts

//! Markdown looks as it will be sent while it is written: the texts of a line are cut where
//! a format begins or ends.

use super::blockquote_lines::find_blockquote_markers;
use super::composer_blockquote::{
    rewrite_multiline_blockquote_marker, snap_selection_out_of_blockquote_marker, split_composer_lines,
    sync_composer_blockquote_lines, ComposerLine,
};
use super::composer_offsets::{capture_selection_offsets, select_composer_range};
use super::markdown_spans::*;
use super::nodes::composer_atomic_token_node::{change_token, token};
use super::nodes::composer_blockquote_marker_node::{
    create_composer_blockquote_marker_node, ComposerBlockquoteMarkerNode,
};
use super::nodes::composer_custom_emoji_node::ComposerCustomEmojiNode;
use super::nodes::composer_mention_node::{presentation, ComposerMentionNode};
use super::nodes::composer_plain_segment_node::ComposerPlainSegmentNode;
use super::nodes::is_plain_text_leaf;
use super::nodes::slash_slot_node::{is_slash_slot_node, slash_slot_wire_text};
use super::nodes::syntax_marker_node::{create_syntax_marker_node, is_syntax_marker_node};
use crate::core::commands::Off;
use crate::core::editor::Editor;
use crate::core::node::{format, Key, Paragraph, ROOT};
use crate::core::update;
use crate::core::wide::{Wide, WideBuf};
use std::rc::Rc;

const STYLE_BY_BIT: [(MarkdownHlFormat, &str); 6] = [
    (
        MarkdownHl::SPOILER,
        "background-color:var(--background-modifier-active,rgba(0,0,0,0.15));border-radius:0.1875rem",
    ),
    (MarkdownHl::HEADING, "font-weight:700"),
    (MarkdownHl::SUBTEXT, "font-size:0.85em;color:var(--text-muted,var(--text-secondary))"),
    (MarkdownHl::LINK, "color:var(--text-link)"),
    (MarkdownHl::CODE_BLOCK, "font-size:0.75em"),
    (MarkdownHl::SILENT, "color:var(--markup-mention-text);font-weight:500"),
];
const LEXICAL_TEXT_FORMATS: [(MarkdownHlFormat, u32); 5] = [
    (MarkdownHl::BOLD, format::BOLD),
    (MarkdownHl::ITALIC, format::ITALIC),
    (MarkdownHl::UNDERLINE, format::UNDERLINE),
    (MarkdownHl::STRIKE, format::STRIKETHROUGH),
    (MarkdownHl::CODE, format::CODE),
];

fn expected_style(format: MarkdownHlFormat) -> Rc<str> {
    let styles: Vec<&str> =
        STYLE_BY_BIT.iter().filter(|(bit, _)| format & bit != 0).map(|(_, style)| *style).collect();
    styles.join(";").into()
}
fn expected_format(format: MarkdownHlFormat) -> u32 {
    LEXICAL_TEXT_FORMATS.iter().filter(|(bit, _)| format & bit != 0).map(|(_, flag)| flag).sum()
}
const SHOWN_FORMATS: u32 =
    format::BOLD | format::ITALIC | format::UNDERLINE | format::STRIKETHROUGH | format::CODE;

pub fn register_composer_markdown_highlight(
    editor: &Editor,
    parser_flags: u32,
    silent_message_prefix: bool,
    max_wire_length: Option<i32>,
) -> Off {
    let weak = editor.downgrade();
    editor.on_transform("root", move |root| {
        if weak.upgrade().is_none_or(|editor| editor.is_composing()) {
            return;
        }
        for child in root.children().into_iter().filter(|child| child.is::<Paragraph>()) {
            let silent = silent_message_prefix && Some(child) == root.first_child();
            reconcile_paragraph(child, parser_flags, silent, max_wire_length);
        }
    })
}

enum Desired {
    Marker(Wide),
    Quote(Wide),
    Content(Wide, MarkdownHlFormat),
    Keep(Key),
}

struct ParagraphSource {
    lines: Vec<ComposerLine>,
    line_sources: Vec<Wide>,
    source: Wide,
}
fn read_paragraph_source(paragraph: Key) -> ParagraphSource {
    let lines = split_composer_lines(paragraph);
    let mut line_sources = Vec::with_capacity(lines.len());
    let mut source = WideBuf::default();
    for (index, line) in lines.iter().enumerate() {
        let mut line_source = WideBuf::default();
        line.nodes.iter().for_each(|node| line_source.push(&node_wire_text(*node)));
        let line_source = line_source.done();
        if index > 0 {
            source.push_str("\n");
        }
        source.push(&line_source);
        line_sources.push(line_source);
    }
    ParagraphSource { lines, line_sources, source: source.done() }
}

/// The paragraph's source and where in it the node begins.
pub fn paragraph_source_position(node: Key) -> Option<(Wide, i32)> {
    let paragraph = node.top_level().filter(|paragraph| paragraph.is::<Paragraph>())?;
    let ParagraphSource { lines, source, .. } = read_paragraph_source(paragraph);
    let mut offset = 0;
    for line in lines {
        for line_node in line.nodes {
            if line_node == node {
                return Some((source, offset));
            }
            offset += node_wire_text(line_node).len();
        }
        offset += 1;
    }
    None
}

fn reconcile_paragraph(paragraph: Key, parser_flags: u32, silent: bool, max_wire_length: Option<i32>) {
    let ParagraphSource { lines, line_sources, source } = read_paragraph_source(paragraph);
    let analysis = analyze_composer_markdown(&source, parser_flags);
    let markers = find_blockquote_markers(&source, &analysis.spans, parser_flags, max_wire_length);
    if rewrite_multiline_blockquote_marker(&lines, markers.multiline) {
        return;
    }
    let spans = if silent { mark_silent_message_prefix(&analysis.spans, &source) } else { analysis.spans.clone() };
    let line_spans = split_spans_by_line(&spans, &line_sources);
    let mut line_start = 0;
    for (index, (line, line_source)) in lines.iter().zip(&line_sources).enumerate() {
        let is_escaped = |offset: i32| analysis.escapes.contains(&(line_start + offset - 1));
        let quote_marker_end = markers.marker_ends.get(index).copied().unwrap_or(0);
        if let Some(spans) = line_spans.get(index).filter(|_| !line.nodes.is_empty()) {
            reconcile_line(&line.nodes, line_source, spans, is_escaped, quote_marker_end);
        }
        line_start += line_source.len() + 1;
    }
    let quoted: Vec<bool> = markers.marker_ends.iter().map(|end| *end > 0).collect();
    sync_composer_blockquote_lines(paragraph, &quoted);
    if quoted.contains(&true) {
        snap_selection_out_of_blockquote_marker();
    }
}

/// How a mention or an emoji looks between the markdown around it.
fn reconcile_token(node: Key, spans: &[MarkdownSpan], start: i32, end: i32, is_escaped: bool) {
    let Some(shown) = token(node) else { return };
    let literal = is_escaped || is_covered_by_code(spans, start, end);
    if shown.literal != literal {
        change_token(node, |token| token.literal = literal);
    }
    let covers = |span: &&MarkdownSpan| span.role == MarkdownRole::Content && span.start <= start && span.end >= end;
    let spoiler = spans.iter().filter(covers).any(|span| span.format & MarkdownHl::SPOILER != 0);
    if shown.spoiler != spoiler {
        change_token(node, |token| token.spoiler = spoiler);
    }
    if let Some(before) = node.with(|mention: &ComposerMentionNode| mention.presentation) {
        let presentation = mention_presentation(spans.iter().find(covers).map_or(MarkdownHl::NONE, |span| span.format));
        if before != presentation {
            node.change(|mention: &mut ComposerMentionNode| mention.presentation = presentation);
        }
    }
}

fn reconcile_line(
    line: &[Key],
    source: &Wide,
    spans: &[MarkdownSpan],
    is_escaped_at: impl Fn(i32) -> bool,
    quote_marker_end: i32,
) {
    let mut desired: Vec<Desired> = Vec::new();
    let mut offset = 0;
    for node in line.iter().copied() {
        let end = offset + node_wire_text(node).len();
        reconcile_token(node, spans, offset, end, is_escaped_at(offset));
        if is_plain_text_leaf(node) {
            for span in spans {
                let (from, to) = (offset.max(span.start), end.min(span.end));
                if to <= from {
                    continue;
                }
                let text = source.slice(from, to);
                match span.role {
                    MarkdownRole::Marker if span.start < quote_marker_end => match desired.last_mut() {
                        Some(Desired::Quote(previous)) => *previous = previous.concat(&text),
                        _ => desired.push(Desired::Quote(text)),
                    },
                    MarkdownRole::Marker => desired.push(Desired::Marker(text)),
                    MarkdownRole::Content => desired.push(Desired::Content(text, span.format)),
                }
            }
        } else {
            desired.push(Desired::Keep(node));
        }
        offset = end;
    }
    if desired.is_empty() || descriptors_match(line, &desired) {
        return;
    }
    let keys = update::selection().map(|selection| selection.points().map(|point| point.key()));
    let selection = capture_selection_offsets();
    apply_descriptors(line, desired);
    let survived = keys.is_some_and(|keys| keys.iter().all(|key| key.is_attached()));
    if let Some(selection) = selection.filter(|_| !survived) {
        select_composer_range(selection.anchor, selection.focus);
    }
}

fn mention_presentation(format: MarkdownHlFormat) -> u32 {
    let flags = [
        (MarkdownHl::ITALIC, presentation::ITALIC),
        (MarkdownHl::UNDERLINE, presentation::UNDERLINE),
        (MarkdownHl::STRIKE, presentation::STRIKE),
        (MarkdownHl::SUBTEXT, presentation::SUBTEXT),
    ];
    flags.into_iter().filter(|(bit, _)| format & bit != 0).map(|(_, flag)| flag).sum()
}

/// What the node is sent as; an emoji of the standard counts with its shortcode.
pub fn node_wire_text(node: Key) -> Wide {
    if is_slash_slot_node(node) {
        return slash_slot_wire_text(node);
    }
    let wire = node.with(|it: &ComposerMentionNode| it.wire.clone());
    let wire = wire.or_else(|| node.with(|it: &ComposerCustomEmojiNode| it.wire.clone()));
    let wire = wire.or_else(|| node.with(|it: &ComposerPlainSegmentNode| it.wire.clone()));
    wire.unwrap_or_else(|| node.text_content())
}

fn descriptors_match(line: &[Key], desired: &[Desired]) -> bool {
    let matches = |node: Key, wanted: &Desired| {
        let holds = |text: &Wide| node.is_text() && node.text_content() == *text;
        match wanted {
            Desired::Keep(kept) => node == *kept,
            Desired::Quote(text) => holds(text) && node.is::<ComposerBlockquoteMarkerNode>(),
            Desired::Marker(text) => {
                holds(text) && is_syntax_marker_node(node) && !node.is::<ComposerBlockquoteMarkerNode>()
            }
            Desired::Content(text, format) => {
                holds(text)
                    && !is_syntax_marker_node(node)
                    && node.format() & SHOWN_FORMATS == expected_format(*format)
                    && node.style() == expected_style(*format)
            }
        }
    };
    line.len() == desired.len() && line.iter().zip(desired).all(|(node, wanted)| matches(*node, wanted))
}

fn build_descriptor_node(wanted: Desired) -> Option<Key> {
    Some(match wanted {
        Desired::Quote(text) => create_composer_blockquote_marker_node(text),
        Desired::Marker(text) => create_syntax_marker_node(text),
        Desired::Content(text, format) => {
            Key::text(text).set_format(expected_format(format)).set_style(expected_style(format))
        }
        Desired::Keep(_) => return None,
    })
}

/// Puts new texts in the place of the old ones, between the nodes that are kept.
fn apply_descriptors(line: &[Key], desired: Vec<Desired>) {
    let mut wanted = desired.into_iter();
    for old in line.split(|node| !is_plain_text_leaf(*node)) {
        let new = wanted.by_ref().map_while(|wanted| match wanted {
            Desired::Keep(_) => None,
            other => Some(other),
        });
        let new: Vec<Desired> = new.collect();
        let Some(anchor) = old.first() else { continue };
        let mut previous: Option<Key> = None;
        for built in new.into_iter().filter_map(build_descriptor_node) {
            match previous {
                None => anchor.insert_before(built),
                Some(previous) => previous.insert_after(built),
            };
            previous = Some(built);
        }
        old.iter().for_each(|node| node.remove(false));
    }
}

/// Every text is looked at again.
pub(super) fn mark_all_texts_dirty() {
    ROOT.all_texts().into_iter().for_each(Key::mark_dirty);
}
