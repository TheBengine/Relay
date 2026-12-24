// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/search/SearchEditorModel.ts

//! The query as the field holds it: one line, with a chip for each filter.

use super::search_token_node::*;
use crate::composer::composer_offsets::first_paragraph;
use crate::core::commands::*;
use crate::core::editor::Editor;
use crate::core::node::{Key, ROOT};
use crate::core::selection::{Point, PointKind, RangeSel};
use crate::core::update::{self, tag, UpdateOptions};
use crate::core::wide::Wide;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchSelectionDirection {
    Backward,
    Forward,
    #[default]
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchSelectionRange {
    pub start: i32,
    pub end: i32,
    pub direction: SearchSelectionDirection,
}
impl SearchSelectionRange {
    pub fn caret(offset: i32) -> Self {
        Self { start: offset, end: offset, direction: SearchSelectionDirection::None }
    }
}

struct SearchSegment {
    text: Wide,
    chip: Option<(SearchChipRole, bool)>,
}

pub const SEARCH_INPUT_MAX_LENGTH: i32 = 2048;
const SEARCH_INPUT_COUNTER_HEADROOM: i32 = SEARCH_INPUT_MAX_LENGTH / 10;

pub fn should_show_search_input_counter(current_length: i32) -> bool {
    SEARCH_INPUT_MAX_LENGTH - current_length <= SEARCH_INPUT_COUNTER_HEADROOM
}

fn normalize_search_input_text(text: &Wide) -> Wide {
    const BREAKS: [u16; 4] = [b'\r' as u16, b'\n' as u16, 0x2028, 0x2029];
    if !text.units().iter().any(|unit| BREAKS.contains(unit)) {
        return text.clone();
    }
    text.units().iter().map(|unit| if BREAKS.contains(unit) { b' ' as u16 } else { *unit }).collect()
}

pub fn insert_search_text(text: &Wide) -> bool {
    let Some(selection) = update::selection() else { return false };
    let kept = ROOT.text_content().len() - selection.text().len();
    let available = SEARCH_INPUT_MAX_LENGTH - kept;
    if available > 0 {
        selection.insert_text(normalize_search_input_text(text).head(available));
    }
    true
}

fn build_search_segments(query: &Wide, tokenize: &SearchTokenizer) -> Vec<SearchSegment> {
    let mut segments = Vec::new();
    let mut position = 0;
    let plain = |from: i32, to: i32| {
        let text = if from < to { query.slice(from, to) } else { Wide::default() };
        (!text.is_empty()).then_some(SearchSegment { text, chip: None })
    };
    for chip in tokenize(query) {
        segments.extend(plain(position, chip.start));
        let text = query.slice(chip.start, chip.end);
        segments.push(SearchSegment { text, chip: Some((chip.role, chip.exclude)) });
        position = chip.end;
    }
    segments.extend(plain(position, query.len()));
    segments
}

fn create_segment_nodes(segments: Vec<SearchSegment>) -> Vec<Key> {
    let create = |segment: SearchSegment| match segment.chip {
        None => Key::text(segment.text),
        Some((role, exclude)) => create_search_token_node(segment.text, role, exclude),
    };
    segments.into_iter().map(create).collect()
}

fn has_same_role(node: Key, segment: &SearchSegment) -> bool {
    node.is_text() && node.with(|token: &SearchTokenNode| (token.role, token.exclude)) == segment.chip
}

/// Puts the chips where the text says they are.
fn reconcile_search_chips(paragraph: Key, tokenize: &SearchTokenizer) {
    let query = normalize_search_input_text(&paragraph.text_content()).head(SEARCH_INPUT_MAX_LENGTH);
    if query.is_empty() {
        return;
    }
    let segments = build_search_segments(&query, tokenize);
    let children = paragraph.children();
    let mut pairs = children.iter().zip(&segments);
    let fits = children.len() == segments.len() && pairs.all(|(child, segment)| has_same_role(*child, segment));
    let differing = || children.iter().zip(&segments).filter(|(child, segment)| child.text_content() != segment.text);
    if fits && differing().next().is_none() {
        return;
    }
    let selection = get_selection_range();
    if fits {
        differing().for_each(|(child, segment)| {
            child.set_text(segment.text.clone());
        });
    } else {
        paragraph.clear();
        paragraph.append(&create_segment_nodes(segments));
    }
    if let Some(selection) = selection {
        apply_search_selection_range(selection);
    }
}

pub fn get_search_query() -> Wide {
    normalize_search_input_text(&ROOT.text_content())
}

pub fn delete_search_chip_at_caret(is_forward: bool, tokenize: &SearchTokenizer) -> bool {
    if update::selection().is_none_or(|selection| !selection.is_collapsed()) {
        return false;
    }
    let Some(range) = get_selection_range() else { return false };
    let chips = tokenize(&get_search_query());
    let Some(chip) = resolve_search_chip_deletion(&chips, range.start, is_forward) else { return false };
    select_range(chip.start, chip.end, SearchSelectionDirection::None);
    if let Some(selection) = update::selection() {
        selection.remove_text();
    }
    true
}

fn refresh_search_chips_after_composition(editor: &Editor) {
    let weak = editor.downgrade();
    view::queue_microtask(move || {
        let Some(editor) = weak.upgrade() else { return };
        editor.update_with(UpdateOptions { discrete: true, ..UpdateOptions::tag(tag::HISTORY_MERGE) }, || {
            ROOT.all_texts().into_iter().for_each(Key::mark_dirty);
        });
    });
}

pub fn register_search_chip_transform(editor: &Editor, tokenize: SearchTokenizer) -> Off {
    let (chips, ended) = (editor.downgrade(), editor.downgrade());
    off_all([
        editor.on_transform("root", move |root| {
            if chips.upgrade().is_none_or(|editor| editor.is_composing()) {
                return;
            }
            let paragraphs = root.children().into_iter().filter(|child| child.kind() == "paragraph");
            paragraphs.for_each(|paragraph| reconcile_search_chips(paragraph, &tokenize));
        }),
        editor.on_transform("linebreak", |node| {
            node.replace(Key::text(" "), false);
        }),
        editor.on_command(COMPOSITION_END, Priority::High, move |_| {
            ended.upgrade().iter().for_each(refresh_search_chips_after_composition);
            false
        }),
    ])
}

fn point_offset(point: &Point, paragraph: Key) -> Option<i32> {
    let children = paragraph.children();
    let length = |children: &[Key]| children.iter().map(|child| child.text_content().len()).sum::<i32>();
    if point.kind() == PointKind::Element {
        let count = (point.offset().max(0) as usize).min(children.len());
        return (point.key() == paragraph).then(|| length(&children[..count]));
    }
    let at = children.iter().position(|child| *child == point.key())?;
    Some(length(&children[..at]) + point.offset())
}

pub fn get_selection_range() -> Option<SearchSelectionRange> {
    let selection = update::selection()?;
    let paragraph = first_paragraph();
    let (anchor, focus) = (point_offset(&selection.anchor, paragraph)?, point_offset(&selection.focus, paragraph)?);
    let direction = match anchor.cmp(&focus) {
        std::cmp::Ordering::Equal => SearchSelectionDirection::None,
        std::cmp::Ordering::Greater => SearchSelectionDirection::Backward,
        std::cmp::Ordering::Less => SearchSelectionDirection::Forward,
    };
    Some(SearchSelectionRange { start: anchor.min(focus), end: anchor.max(focus), direction })
}

fn set_point_at_offset(point: &Point, paragraph: Key, offset: i32) {
    let children = paragraph.children();
    let (offset, mut from) = (offset.max(0), 0);
    for child in &children {
        let end = from + child.text_content().len();
        if child.is_text() && offset <= end {
            return point.set(*child, (offset - from).max(0), PointKind::Text);
        }
        from = end;
    }
    point.set(paragraph, children.len() as i32, PointKind::Element);
}

fn select_range(start: i32, end: i32, direction: SearchSelectionDirection) {
    let paragraph = first_paragraph();
    let to = end.clamp(0, paragraph.text_content().len());
    let from = if end < start { to } else { start.clamp(0, to) };
    let (anchor, focus) = if direction == SearchSelectionDirection::Backward { (to, from) } else { (from, to) };
    let selection = RangeSel::at_root();
    set_point_at_offset(&selection.anchor, paragraph, anchor);
    set_point_at_offset(&selection.focus, paragraph, focus);
    update::set_selection(Some(selection));
}

pub fn apply_search_selection_range(range: SearchSelectionRange) {
    select_range(range.start, range.end, range.direction);
}

pub fn select_offset(offset: i32) {
    select_range(offset, offset, SearchSelectionDirection::None);
}

/// Without a selection the caret goes behind everything.
pub fn replace_search_document_from_query(
    query: &Wide,
    selection: Option<SearchSelectionRange>,
    tokenize: &SearchTokenizer,
) {
    ROOT.clear();
    let paragraph = Key::paragraph();
    ROOT.append(&[paragraph]);
    let query = normalize_search_input_text(query);
    paragraph.append(&create_segment_nodes(build_search_segments(&query, tokenize)));
    match selection {
        Some(selection) => apply_search_selection_range(selection),
        None => {
            let caret = RangeSel::at_root();
            caret.points().iter().for_each(|point| point.set(paragraph, paragraph.size(), PointKind::Element));
            update::set_selection(Some(caret));
        }
    }
}
