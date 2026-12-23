// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/composerOffsets.ts

//! The composer's text as one string, and its nodes found by their place in it.

use super::blockquote_lines::{blockquote_content_range, BlockquoteLine};
use super::composer_insert_payload::ComposerInsertPayload;
use super::markdown_spans::SourceRange;
use super::nodes::composer_atomic_token_node::token;
use super::nodes::composer_blockquote_line_node::is_composer_blockquote_line_node;
use super::nodes::composer_blockquote_marker_node::ComposerBlockquoteMarkerNode;
use super::nodes::composer_custom_emoji_node::create_composer_custom_emoji_node;
use super::nodes::composer_mention_node::create_composer_mention_node;
use super::nodes::composer_plain_segment_node::{create_composer_plain_segment_node, ComposerPlainSegmentNode};
use super::nodes::composer_standard_emoji_node::create_composer_standard_emoji_node;
use super::nodes::syntax_marker_node::is_syntax_marker_node;
use super::textarea_segment_manager::MentionSegmentType;
use crate::core::dom::{self, Points};
use crate::core::editor::Editor;
use crate::core::node::{Key, ROOT};
use crate::core::selection::{Point, PointKind, RangeSel};
use crate::core::update;
use crate::core::wide::{Wide, WideBuf};
use std::collections::HashMap;

pub use super::composer_wrap::{query_composer_selection_wrappers, wrap_composer_selection, SelectionWrappers};

pub fn first_paragraph() -> Key {
    if let Some(first) = ROOT.first_child().filter(|first| first.kind() == "paragraph") {
        return first;
    }
    let paragraph = Key::paragraph();
    ROOT.clear();
    ROOT.append(&[paragraph]);
    paragraph
}

type DisplayPoint = (Key, i32, PointKind);

pub(super) struct DisplayLeaf {
    node: Key,
    start: i32,
    end: i32,
    before: DisplayPoint,
    after: DisplayPoint,
}
pub(super) struct DisplayLayout {
    pub text: Wide,
    leaves: Vec<DisplayLeaf>,
    element_boundaries: HashMap<Key, Vec<i32>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComposerSelectionOffsets {
    pub anchor: i32,
    pub focus: i32,
}
impl ComposerSelectionOffsets {
    pub fn range(self) -> SourceRange {
        SourceRange { start: self.anchor.min(self.focus), end: self.anchor.max(self.focus) }
    }
    pub fn is_collapsed(self) -> bool {
        self.anchor == self.focus
    }
}

pub(super) fn build_display_layout() -> DisplayLayout {
    struct Build {
        text: WideBuf,
        leaves: Vec<DisplayLeaf>,
        boundaries: HashMap<Key, Vec<i32>>,
    }
    impl Build {
        fn visit(&mut self, node: Key, parent: Key, index: i32) {
            if node.is_element() {
                let mut boundaries = vec![self.text.len()];
                for (index, child) in node.children().into_iter().enumerate() {
                    self.visit(child, node, index as i32);
                    boundaries.push(self.text.len());
                }
                self.boundaries.insert(node, boundaries);
                return;
            }
            let start = self.text.len();
            self.text.push(&node.text_content());
            self.leaves.push(DisplayLeaf {
                node,
                start,
                end: self.text.len(),
                before: (parent, index, PointKind::Element),
                after: (parent, index + 1, PointKind::Element),
            });
        }
    }
    let mut build = Build { text: WideBuf::default(), leaves: Vec::new(), boundaries: HashMap::new() };
    let mut root = vec![0];
    for (index, block) in ROOT.children().into_iter().enumerate() {
        if index > 0 {
            build.text.push_str("\n");
            root[index] = build.text.len();
        }
        build.visit(block, ROOT, index as i32);
        root.push(build.text.len());
    }
    build.boundaries.insert(ROOT, root);
    DisplayLayout { text: build.text.done(), leaves: build.leaves, element_boundaries: build.boundaries }
}

impl DisplayLayout {
    fn leaf(&self, node: Key) -> Option<&DisplayLeaf> {
        self.leaves.iter().find(|leaf| leaf.node == node)
    }
    /// The source stops with an error at a point outside the text; here there is no offset then.
    fn offset_of(&self, point: &Point) -> Option<i32> {
        let offset = point.offset().max(0);
        if point.is_text() {
            return self.leaf(point.key()).map(|leaf| (leaf.start + offset).min(leaf.end));
        }
        let boundaries = self.element_boundaries.get(&point.key())?;
        boundaries.get(offset as usize).or(boundaries.last()).copied()
    }
    pub fn selection(&self) -> Option<ComposerSelectionOffsets> {
        let selection = update::selection()?;
        Some(ComposerSelectionOffsets {
            anchor: self.offset_of(&selection.anchor)?,
            focus: self.offset_of(&selection.focus)?,
        })
    }
    pub fn blockquote_lines(&self) -> Vec<BlockquoteLine> {
        let line = |leaf: &DisplayLeaf| {
            let parent = leaf.node.parent().filter(|parent| is_composer_blockquote_line_node(*parent))?;
            let starts_it = leaf.node.is::<ComposerBlockquoteMarkerNode>() && parent.first_child() == Some(leaf.node);
            let end = *self.element_boundaries.get(&parent).filter(|_| starts_it)?.last()?;
            Some(BlockquoteLine { start: leaf.start, content_start: leaf.end, end })
        };
        self.leaves.iter().filter_map(line).collect()
    }
    fn atom_ranges(&self) -> Vec<SourceRange> {
        let is_atom = |leaf: &&DisplayLeaf| leaf.node.is::<ComposerPlainSegmentNode>() || token(leaf.node).is_some();
        self.leaves.iter().filter(is_atom).map(|leaf| SourceRange { start: leaf.start, end: leaf.end }).collect()
    }
    /// The text with an `x` for every unit of a mention or an emoji.
    pub fn scan_text(&self) -> Wide {
        let mut units = self.text.units().to_vec();
        for range in self.atom_ranges() {
            if let Some(atom) = units.get_mut(range.start as usize..range.end as usize) {
                atom.fill(b'x' as u16);
            }
        }
        units.into_iter().collect()
    }
    fn point_at(&self, offset: i32) -> DisplayPoint {
        let offset = offset.clamp(0, self.text.len());
        let texts = || self.leaves.iter().filter(|leaf| leaf.node.is_text());
        let contents = || texts().filter(|leaf| !is_syntax_marker_node(leaf.node));
        let text = texts()
            .find(|leaf| offset > leaf.start && offset < leaf.end)
            .or_else(|| contents().find(|leaf| offset == leaf.start))
            .or_else(|| contents().find(|leaf| offset == leaf.end));
        if let Some(leaf) = text {
            return (leaf.node, offset - leaf.start, PointKind::Text);
        }
        for leaf in &self.leaves {
            if offset <= leaf.start {
                return leaf.before;
            }
            if offset <= leaf.end {
                return leaf.after;
            }
        }
        match ROOT.first_child().filter(|first| first.is_element() && first.is_empty()) {
            Some(first) => (first, 0, PointKind::Element),
            None => (ROOT, ROOT.size(), PointKind::Element),
        }
    }
    fn select(&self, anchor: i32, focus: i32) {
        update::set_selection(Some(RangeSel::new(self.point_at(anchor), self.point_at(focus), 0, "".into())));
    }
}

pub fn get_composer_drop_offset(editor: &Editor, client_x: i32, client_y: i32) -> Option<i32> {
    let root = editor.root_element()?;
    let hit = dom::range_from_point(client_x as f64, client_y as f64)?;
    if !root.contains(hit.start_container().ok().as_ref()) {
        return None;
    }
    let selection = RangeSel::at_root();
    selection.apply_dom_range(&Points::of_range(&hit));
    build_display_layout().offset_of(&selection.anchor)
}

pub fn expand_composer_selection_to_lines() {
    let layout = build_display_layout();
    let Some(SourceRange { start, end }) = layout.selection().map(ComposerSelectionOffsets::range) else { return };
    let line_start = layout.text.head(start).units().iter().rposition(|unit| *unit == b'\n' as u16);
    let line_end = layout.text.find("\n", start.max(end - 1));
    layout.select(line_start.map_or(0, |at| at as i32 + 1), line_end.unwrap_or(layout.text.len()));
}

pub fn get_composer_node_display_start(node: Key) -> Option<i32> {
    build_display_layout().leaf(node).map(|leaf| leaf.start)
}

pub fn capture_selection_offsets() -> Option<ComposerSelectionOffsets> {
    build_display_layout().selection()
}

pub struct ComposerBlockquoteState {
    pub scan_text: Wide,
    pub selection: Option<ComposerSelectionOffsets>,
    pub lines: Vec<BlockquoteLine>,
    pub atoms: Vec<SourceRange>,
}

pub fn get_composer_blockquote_state() -> ComposerBlockquoteState {
    let layout = build_display_layout();
    ComposerBlockquoteState {
        scan_text: layout.scan_text(),
        selection: layout.selection(),
        lines: layout.blockquote_lines(),
        atoms: layout.atom_ranges(),
    }
}

pub fn get_composer_content_selection_range() -> Option<SourceRange> {
    let layout = build_display_layout();
    let offsets = layout.selection()?;
    Some(blockquote_content_range(&layout.blockquote_lines(), offsets.anchor, offsets.focus))
}

pub fn get_composer_selection_range() -> Option<SourceRange> {
    capture_selection_offsets().map(ComposerSelectionOffsets::range)
}

pub fn get_text_up_to_cursor() -> Wide {
    let layout = build_display_layout();
    layout.selection().map(|offsets| layout.text.head(offsets.anchor)).unwrap_or_default()
}

pub fn get_composer_display_text() -> Wide {
    build_display_layout().text
}

pub fn get_composer_scan_text() -> Wide {
    build_display_layout().scan_text()
}

pub fn select_composer_range(anchor: i32, focus: i32) {
    if ROOT.is_empty() {
        first_paragraph();
    }
    build_display_layout().select(anchor, focus);
}

pub fn select_composer_offset(offset: i32) {
    select_composer_range(offset, offset);
}

pub fn select_composer_node_boundary(node: Key, after: bool) {
    let layout = build_display_layout();
    let offset = layout.leaf(node).map_or(layout.text.len(), |leaf| if after { leaf.end } else { leaf.start });
    layout.select(offset, offset);
}

pub fn create_composer_insert_node(payload: &ComposerInsertPayload, plain_text: bool) -> Key {
    match payload.clone() {
        ComposerInsertPayload::Mention { mention_type, id, display, wire } => match plain_text {
            true => create_composer_plain_segment_node(mention_type, id, display, wire),
            false => create_composer_mention_node(mention_type, id, display, wire),
        },
        ComposerInsertPayload::CustomEmoji { emoji_id, animated, display, wire } => match plain_text {
            true => create_composer_plain_segment_node(MentionSegmentType::Emoji, emoji_id, display, wire),
            false => create_composer_custom_emoji_node(emoji_id, animated, display, wire),
        },
        ComposerInsertPayload::StandardEmoji { name, surrogate, url, display } => match plain_text {
            true => Key::text(display),
            false => create_composer_standard_emoji_node(name, surrogate, url, display),
        },
        ComposerInsertPayload::Text { text } => Key::text(text),
    }
}

/// Spaces around what is inserted. Without `trailing` one follows everything but text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ComposerInsertSpacing {
    pub leading: Option<bool>,
    pub trailing: Option<bool>,
}
impl ComposerInsertSpacing {
    pub const NONE: Self = Self { leading: Some(false), trailing: Some(false) };
}

pub fn replace_composer_range(
    start: i32,
    end: i32,
    payload: &ComposerInsertPayload,
    spacing: ComposerInsertSpacing,
    plain_text: bool,
) {
    let is_text = matches!(payload, ComposerInsertPayload::Text { .. });
    let leading = spacing.leading.unwrap_or(false);
    let trailing = spacing.trailing.unwrap_or(!is_text);
    let (start, end) = (start.min(end), start.max(end));
    select_composer_range(start, end);
    let Some(selection) = update::selection() else { return };
    let spaces = leading as i32 + trailing as i32;
    if let ComposerInsertPayload::Text { text } = payload {
        let space = |wanted: bool| Wide::from(if wanted { " " } else { "" });
        let spaced = space(leading).concat(text).concat(&space(trailing));
        if spaced.is_empty() {
            selection.insert_text("");
        } else {
            selection.insert_raw_text(&spaced);
        }
        select_composer_offset(start + text.len() + spaces);
        return;
    }
    let node = create_composer_insert_node(payload, plain_text);
    let mut nodes = vec![node];
    if leading {
        nodes.insert(0, Key::text(" "));
    }
    if trailing {
        nodes.push(Key::text(" "));
    }
    selection.insert_nodes(&nodes);
    select_composer_offset(start + node.text_content().len() + spaces);
}

/// `$replaceComposerRange` with a text and no spaces.
pub fn replace_composer_text(start: i32, end: i32, text: impl Into<Wide>) {
    let payload = ComposerInsertPayload::Text { text: text.into() };
    replace_composer_range(start, end, &payload, ComposerInsertSpacing::NONE, false);
}

pub fn is_composer_empty() -> bool {
    build_display_layout().text.is_empty()
}
