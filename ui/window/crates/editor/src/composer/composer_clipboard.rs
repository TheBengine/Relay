// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerClipboard.ts

//! Cut, copy, paste and drag with mentions, emoji and arguments kept as what they are.

use super::composer_link_paste::resolve_pasted_link_insertion;
use super::composer_offsets::*;
use super::composer_serialization::{
    create_composer_segment_nodes, is_valid_composer_segment, project_composer, push_text_nodes,
};
use super::blockquote_paste::plan_blockquote_paste;
use super::markdown_spans::SourceRange;
use super::nodes::slash_slot_node::{select_slash_slot_value_end, slash_slot_around, SlashSlotNode};
use super::parser::ParserFlags;
use super::slash_slot_persistence::{SlashSlotValidity, COMPOSER_SLASH_SLOT_STATE_MAX_ID_LENGTH};
use super::textarea_segment_manager::{MentionSegment, TextareaSegmentManager};
use crate::core::commands::*;
use crate::core::dom;
use crate::core::node::{Key, ROOT};
use crate::core::update::{self, tag};
use crate::core::wide::{Wide, WideBuf};
use base::text::utf16_len;
use serde::Serialize;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use web_sys::{DataTransfer, DragEvent};

pub use super::blockquote_paste::PastedText as ComposerClipboardSlice;

pub const FLUXER_COMPOSER_CLIPBOARD_MIME: &str = "application/x-fluxer-composer+json";
const COMPOSER_CLIPBOARD_VERSION: u32 = 1;
const COMPOSER_CLIPBOARD_MAX_PAYLOAD_LENGTH: usize = 262_144;
pub const COMPOSER_CLIPBOARD_MAX_DISPLAY_LENGTH: i32 = 65_536;
const COMPOSER_CLIPBOARD_MAX_SEGMENTS: usize = 512;
const COMPOSER_CLIPBOARD_MAX_TRUSTED_PAYLOADS: usize = 32;
const COMPOSER_CLIPBOARD_MAX_SEGMENT_TEXT_LENGTH: i32 = 65_536;
const COMPOSER_CLIPBOARD_MAX_TRUSTED_PAYLOAD_LENGTH: usize = 1_048_576;

/// What was written to a clipboard here. Only text that is exactly one of these is read back,
/// so what it says need not be read again.
struct Trusted {
    serialized: String,
    slice: ComposerClipboardSlice,
}
thread_local! {
    static TRUSTED: RefCell<VecDeque<Trusted>> = const { RefCell::new(VecDeque::new()) };
    static TRUSTED_DRAG: RefCell<Option<Trusted>> = const { RefCell::new(None) };
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SegmentJson<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    id: &'a str,
    display_text: String,
    actual_text: String,
    start: i32,
    end: i32,
}
#[derive(Serialize)]
struct PayloadJson<'a> {
    version: u32,
    token: String,
    display: String,
    segments: Vec<SegmentJson<'a>>,
}

fn is_valid_slice(slice: &ComposerClipboardSlice) -> bool {
    let is_bounded = |text: &Wide| (1..=COMPOSER_CLIPBOARD_MAX_SEGMENT_TEXT_LENGTH).contains(&text.len());
    let mut minimum_start = 0;
    let mut is_valid = |segment: &MentionSegment| {
        let start = std::mem::replace(&mut minimum_start, segment.end);
        (1..=COMPOSER_SLASH_SLOT_STATE_MAX_ID_LENGTH).contains(&utf16_len(&segment.id))
            && is_bounded(&segment.display_text)
            && !segment.display_text.has("\n")
            && !segment.display_text.has("\r")
            && is_bounded(&segment.actual_text)
            && is_valid_composer_segment(&slice.display, segment, start)
    };
    (1..=COMPOSER_CLIPBOARD_MAX_DISPLAY_LENGTH).contains(&slice.display.len())
        && slice.segments.len() <= COMPOSER_CLIPBOARD_MAX_SEGMENTS
        && slice.segments.iter().all(&mut is_valid)
}

fn slice_to_wire(slice: &ComposerClipboardSlice) -> Wide {
    let mut manager = TextareaSegmentManager::default();
    manager.set_segments(slice.segments.clone());
    manager.display_to_actual(&slice.display)
}

pub fn get_composer_clipboard_text_plain(slice: &ComposerClipboardSlice) -> Option<Wide> {
    is_valid_slice(slice).then(|| slice_to_wire(slice))
}

fn get_composer_clipboard_selection() -> Option<ComposerClipboardSlice> {
    let SourceRange { start, end } = get_composer_selection_range().filter(|range| range.start != range.end)?;
    let projection = project_composer();
    let inside = projection.segments.iter().filter(|segment| segment.start >= start && segment.end <= end);
    let segments = inside.map(|segment| segment.moved(-start)).collect();
    let slice = ComposerClipboardSlice { display: projection.display.slice(start, end), segments };
    is_valid_slice(&slice).then_some(slice)
}

fn mint_trusted_payload(slice: ComposerClipboardSlice) -> Option<Trusted> {
    let segments = slice.segments.iter().map(|segment| SegmentJson {
        kind: segment.kind.as_str(),
        id: &segment.id,
        display_text: segment.display_text.text(),
        actual_text: segment.actual_text.text(),
        start: segment.start,
        end: segment.end,
    });
    let segments = segments.collect();
    let (version, token) = (COMPOSER_CLIPBOARD_VERSION, dom::random_uuid());
    let payload = PayloadJson { version, token, display: slice.display.text(), segments };
    let serialized = serde_json::to_string(&payload).ok()?;
    let fits = utf16_len(&serialized) <= COMPOSER_CLIPBOARD_MAX_PAYLOAD_LENGTH;
    fits.then_some(Trusted { serialized, slice })
}

fn serialize_composer_clipboard_slice(slice: ComposerClipboardSlice) -> Option<String> {
    let minted = mint_trusted_payload(slice)?;
    let serialized = minted.serialized.clone();
    TRUSTED.with_borrow_mut(|all| {
        all.push_back(minted);
        let length = |all: &VecDeque<Trusted>| all.iter().map(|it| utf16_len(&it.serialized)).sum::<usize>();
        while all.len() > COMPOSER_CLIPBOARD_MAX_TRUSTED_PAYLOADS
            || length(all) > COMPOSER_CLIPBOARD_MAX_TRUSTED_PAYLOAD_LENGTH
        {
            all.pop_front();
        }
    });
    Some(serialized)
}

pub fn parse_composer_clipboard_slice(serialized: &str) -> Option<ComposerClipboardSlice> {
    let read = |trusted: &Trusted| (trusted.serialized == serialized).then(|| trusted.slice.clone());
    if serialized.is_empty() {
        return None;
    }
    let copied = TRUSTED.with_borrow(|all| all.iter().find_map(read));
    copied.or_else(|| TRUSTED_DRAG.with_borrow(|drag| drag.as_ref().and_then(read)))
}

fn create_slice_nodes(slice: &ComposerClipboardSlice, plain_text: bool) -> Vec<Key> {
    let mut nodes = Vec::new();
    let mut cursor = 0;
    for segment in &slice.segments {
        push_text_nodes(&mut nodes, &slice.display.slice(cursor, segment.start));
        nodes.extend(create_composer_segment_nodes(segment, plain_text));
        cursor = segment.end;
    }
    push_text_nodes(&mut nodes, &slice.display.tail(cursor));
    nodes
}

fn select_slash_slot_offset(slot: Key, offset: i32) {
    let mut consumed = 0;
    for (index, child) in slot.children().into_iter().enumerate() {
        let index = index as i32;
        if child.is_line_break() {
            if offset <= consumed {
                slot.select(Some(index), Some(index));
                return;
            }
            consumed += 1;
            if offset <= consumed {
                slot.select(Some(index + 1), Some(index + 1));
                return;
            }
        } else if child.is_text() {
            let length = child.text_size();
            if offset <= consumed + length {
                let offset = (offset - consumed).max(0);
                child.select(Some(offset), Some(offset));
                return;
            }
            consumed += length;
        }
    }
    select_slash_slot_value_end(slot);
}

/// The text before the slot, in the units of the display.
fn slot_display_start(slot: Key) -> Option<i32> {
    fn visit(node: Key, target: Key, offset: &mut i32) -> bool {
        if node == target {
            return true;
        }
        if node.is_element() {
            return node.children().into_iter().any(|child| visit(child, target, offset));
        }
        *offset += node.text_content().len();
        false
    }
    let mut offset = 0;
    ROOT.children().into_iter().enumerate().find_map(|(index, block)| {
        offset += (index > 0) as i32;
        visit(block, slot, &mut offset).then_some(offset)
    })
}

fn replace_slash_slot_range(slot: Key, range: SourceRange, replacement: &Wide) -> bool {
    let Some(slot_start) = slot_display_start(slot) else { return false };
    let text = slot.text_content();
    let start = (range.start - slot_start).clamp(0, text.len());
    let end = (range.end - slot_start).clamp(start, text.len());
    let mut nodes = Vec::new();
    push_text_nodes(&mut nodes, &text.splice(start, end - start, replacement));
    slot.clear();
    slot.append(&nodes);
    slot.change(|slot: &mut SlashSlotNode| {
        slot.resolve(None, Wide::default());
        slot.set_validity(SlashSlotValidity::Neutral);
        slot.validation_error = None;
        slot.touched = true;
    });
    select_slash_slot_offset(slot, start + replacement.len());
    true
}

pub fn insert_composer_clipboard_slice(slice: &ComposerClipboardSlice, plain_text: bool, parser_flags: u32) -> bool {
    let Some(selection) = update::selection().filter(|_| is_valid_slice(slice)) else { return false };
    let ComposerBlockquoteState { scan_text, selection: offsets, lines, .. } = get_composer_blockquote_state();
    let Some(range) = offsets.map(ComposerSelectionOffsets::range) else { return false };
    let slot = slash_slot_around(selection.anchor.key());
    if let Some(slot) = slot.filter(|_| slot == slash_slot_around(selection.focus.key())) {
        return replace_slash_slot_range(slot, range, &slice_to_wire(slice));
    }
    let pasted = plan_blockquote_paste(&scan_text, &lines, range.start, range.end, slice, parser_flags);
    let nodes = create_slice_nodes(&pasted, plain_text);
    if !nodes.is_empty() {
        selection.insert_nodes(&nodes);
    } else if range.start != range.end {
        selection.remove_text();
    }
    select_composer_offset(range.start + pasted.display.len());
    true
}

/// `segments` name what they stand for by its place in `pasted_text`.
fn create_pasted_slice(pasted_text: &Wide, segments: &[MentionSegment]) -> ComposerClipboardSlice {
    let mut display = WideBuf::default();
    let mut source_cursor = 0;
    let mut projected = Vec::with_capacity(segments.len());
    for segment in segments {
        display.push(&pasted_text.slice(source_cursor, segment.start));
        let start = display.len();
        display.push(&segment.display_text);
        projected.push(MentionSegment { start, end: display.len(), ..segment.clone() });
        source_cursor = segment.end;
    }
    display.push(&pasted_text.tail(source_cursor));
    ComposerClipboardSlice { display: display.done(), segments: projected }
}

pub fn insert_composer_pasted_text(
    pasted_text: &Wide,
    segments: &[MentionSegment],
    plain_text: bool,
    parser_flags: u32,
) -> bool {
    let mut slice = create_pasted_slice(pasted_text, segments);
    if !is_valid_slice(&slice) {
        slice = ComposerClipboardSlice { display: pasted_text.clone(), segments: Vec::new() };
    }
    insert_composer_clipboard_slice(&slice, plain_text, parser_flags)
}

fn write_composer_clipboard_selection(transfer: &DataTransfer) -> bool {
    let Some(slice) = get_composer_clipboard_selection() else { return false };
    dom::set_data(transfer, "text/plain", &slice_to_wire(&slice).js());
    if let Some(serialized) = serialize_composer_clipboard_slice(slice) {
        dom::set_data(transfer, FLUXER_COMPOSER_CLIPBOARD_MIME, &serialized.into());
    }
    true
}

fn write_composer_drag_slice(transfer: &DataTransfer) {
    let minted = get_composer_clipboard_selection().and_then(mint_trusted_payload);
    if let Some(minted) = &minted {
        dom::set_data(transfer, FLUXER_COMPOSER_CLIPBOARD_MIME, &minted.serialized.as_str().into());
    }
    TRUSTED_DRAG.set(minted);
}

/// What the commands ask while the field is shown.
pub struct ComposerClipboardCommandState {
    pub plain_text: Box<dyn Fn() -> bool>,
    pub is_editable: Box<dyn Fn() -> bool>,
    pub markdown_parser_flags: Box<dyn Fn() -> u32>,
}

fn paste_as_link(transfer: &DataTransfer) -> bool {
    let range = get_composer_content_selection_range().filter(|range| range.start != range.end);
    let Some(SourceRange { start, end }) = range else { return false };
    let pasted = Wide::from_js(&dom::get_data(transfer, "text/plain"));
    let selected = get_composer_display_text().slice(start, end);
    let Some(replacement) = resolve_pasted_link_insertion(&pasted, &selected) else { return false };
    replace_composer_text(start, end, replacement);
    true
}

pub fn register_composer_clipboard_commands(
    editor: &crate::core::editor::Editor,
    state: ComposerClipboardCommandState,
) -> Off {
    let state = Rc::new(state);
    let with = || state.clone();
    let (link, drag, cut, paste) = (with(), with(), with(), with());
    let pasted = |event: &web_sys::Event| {
        update::add_tag(tag::PASTE);
        event.prevent_default();
        true
    };
    off_all([
        editor.on_command(PASTE, Priority::Critical, move |event| {
            if !(link.is_editable)() || (link.markdown_parser_flags)() & ParserFlags::ALLOW_MASKED_LINKS == 0 {
                return false;
            }
            dom::clipboard(event).is_some_and(|transfer| paste_as_link(&transfer)) && pasted(event)
        }),
        editor.on_command(DRAGSTART, Priority::Normal, move |event| {
            let transfer = event.unchecked_ref::<DragEvent>().data_transfer();
            if let Some(transfer) = transfer.filter(|_| (drag.is_editable)()) {
                write_composer_drag_slice(&transfer);
            }
            false
        }),
        editor.on_command(COPY, Priority::Normal, |event| {
            let transfer = event.as_ref().and_then(dom::clipboard);
            let Some((event, transfer)) = event.as_ref().zip(transfer) else { return false };
            if !write_composer_clipboard_selection(&transfer) {
                return false;
            }
            event.prevent_default();
            true
        }),
        editor.on_command(CUT, Priority::Normal, move |event| {
            let transfer = event.as_ref().and_then(dom::clipboard).filter(|_| (cut.is_editable)());
            let Some((event, transfer)) = event.as_ref().zip(transfer) else { return false };
            if !write_composer_clipboard_selection(&transfer) {
                return false;
            }
            let Some(selection) = update::selection().filter(|it| !it.is_collapsed()) else { return false };
            selection.remove_text();
            update::add_tag(tag::CUT);
            event.prevent_default();
            true
        }),
        editor.on_command(PASTE, Priority::Normal, move |event| {
            let transfer = dom::clipboard(event).filter(|_| (paste.is_editable)());
            let Some(transfer) = transfer else { return false };
            let serialized = String::from(dom::get_data(&transfer, FLUXER_COMPOSER_CLIPBOARD_MIME));
            let slice = parse_composer_clipboard_slice(&serialized);
            let insert = |slice| {
                insert_composer_clipboard_slice(slice, (paste.plain_text)(), (paste.markdown_parser_flags)())
            };
            slice.as_ref().is_some_and(insert) && pasted(event)
        }),
    ])
}
