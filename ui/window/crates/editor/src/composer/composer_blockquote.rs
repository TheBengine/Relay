// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/ComposerBlockquote.ts

//! Quoted lines: their elements, and what keys, pasting and dropping do at their markers.

use super::blockquote_lines::*;
use super::blockquote_paste::{plan_blockquote_paste, PastedText};
use super::composer_clipboard::{
    insert_composer_clipboard_slice, parse_composer_clipboard_slice, ComposerClipboardSlice,
    COMPOSER_CLIPBOARD_MAX_DISPLAY_LENGTH, FLUXER_COMPOSER_CLIPBOARD_MIME,
};
use super::composer_ime::is_ime_composing;
use super::composer_offsets::*;
use crate::core::commands::*;
use crate::core::dom;
use crate::core::editor::Editor;
use crate::core::plain_text::{drag_source, is_shown, tell_dropped_elsewhere};
use crate::core::update::{self, tag};
use crate::core::wide::Wide;
use wasm_bindgen::JsCast;
use web_sys::{DataTransfer, DragEvent, KeyboardEvent};

pub use super::composer_blockquote_nodes::{
    rewrite_multiline_blockquote_marker, split_composer_lines, sync_composer_blockquote_lines, ComposerLine,
};

fn apply_blockquote_plan(
    editor: &Editor,
    planner: impl FnOnce(&ComposerBlockquoteState, i32) -> Option<BlockquoteEdit>,
) -> bool {
    if editor.is_composing() {
        return false;
    }
    let state = get_composer_blockquote_state();
    let caret = state.selection.filter(|selection| selection.is_collapsed() && !state.lines.is_empty());
    let Some(edit) = caret.and_then(|caret| planner(&state, caret.anchor)) else { return false };
    replace_composer_text(edit.start, edit.end, edit.text);
    select_composer_offset(edit.caret);
    true
}

fn insert_text_into_blockquote(editor: &Editor, text: Wide, parser_flags: u32) -> bool {
    if editor.is_composing() {
        return false;
    }
    let ComposerBlockquoteState { scan_text, selection, lines, .. } = get_composer_blockquote_state();
    let Some(range) = selection.map(ComposerSelectionOffsets::range) else { return false };
    if !is_inside_blockquote_content(&lines, range.start) {
        return false;
    }
    let slice = PastedText { display: text, segments: Vec::new() };
    let planned = plan_blockquote_paste(&scan_text, &lines, range.start, range.end, &slice, parser_flags);
    planned.display != slice.display && insert_composer_clipboard_slice(&slice, false, parser_flags)
}

fn read_dragged_slice(transfer: &DataTransfer) -> Option<ComposerClipboardSlice> {
    let get = |kind: &str| Wide::from_js(&dom::get_data(transfer, kind));
    if let Some(slice) = parse_composer_clipboard_slice(&get(FLUXER_COMPOSER_CLIPBOARD_MIME).text()) {
        return Some(slice);
    }
    let display = get("text/plain");
    let fits = !display.is_empty() && display.len() <= COMPOSER_CLIPBOARD_MAX_DISPLAY_LENGTH;
    fits.then(|| PastedText { display, segments: Vec::new() })
}

fn insert_dropped_slice(caret: i32, slice: &ComposerClipboardSlice, parser_flags: u32) {
    select_composer_offset(caret);
    snap_selection_out_of_blockquote_marker();
    insert_composer_clipboard_slice(slice, false, parser_flags);
    update::add_tag(tag::PASTE);
}

fn move_dropped_text_into_blockquote(editor: &Editor, event: &DragEvent, parser_flags: u32) -> bool {
    let transfer = event.data_transfer().filter(|_| !editor.is_composing());
    let source = transfer.as_ref().and_then(drag_source);
    let Some((transfer, source)) = transfer.zip(source) else { return false };
    let Some(slice) = read_dragged_slice(&transfer) else { return false };
    let Some(dropped) = get_composer_drop_offset(editor, event.client_x(), event.client_y()) else { return false };
    if source != editor.id() {
        if !is_shown(source) {
            return false;
        }
        insert_dropped_slice(dropped, &slice, parser_flags);
        tell_dropped_elsewhere(source);
        event.prevent_default();
        return true;
    }
    let selection = capture_selection_offsets().filter(|selection| !selection.is_collapsed());
    let Some(range) = selection.map(ComposerSelectionOffsets::range) else { return false };
    let Some(caret) = plan_blockquote_drop_caret(range.start, range.end, dropped) else { return false };
    replace_composer_text(range.start, range.end, "");
    insert_dropped_slice(caret, &slice, parser_flags);
    event.prevent_default();
    true
}

pub fn snap_selection_out_of_blockquote_marker() {
    let ComposerBlockquoteState { selection, lines, .. } = get_composer_blockquote_state();
    let Some(selection) = selection.filter(|_| !lines.is_empty()) else { return };
    let resolved = resolve_blockquote_selection(&lines, selection.anchor, selection.focus);
    if (resolved.anchor, resolved.focus) != (selection.anchor, selection.focus) {
        select_composer_range(resolved.anchor, resolved.focus);
    }
}

fn is_focus_rtl(editor: &Editor) -> bool {
    let block = update::selection().and_then(|selection| selection.focus.key().top_level());
    let dom = block.and_then(|block| editor.element_of(block));
    dom.is_some_and(|dom| dom::is_rtl(&dom))
}

fn is_word_move(event: &KeyboardEvent) -> bool {
    matches!(event.key().as_str(), "ArrowLeft" | "ArrowRight")
        && !event.meta_key()
        && !event.alt_key()
        && event.ctrl_key()
}

/// The caret steps over a marker as if it were not there.
fn move_across_blockquote_marker(editor: &Editor, event: &KeyboardEvent, is_left: bool, by_word: bool) -> bool {
    if is_ime_composing(event) || editor.is_composing() {
        return false;
    }
    let ComposerBlockquoteState { selection, lines, .. } = get_composer_blockquote_state();
    let selection = selection.filter(|it| !lines.is_empty() && (event.shift_key() || it.is_collapsed()));
    let Some(selection) = selection else { return false };
    let is_backward = is_left != is_focus_rtl(editor);
    if by_word && !is_backward {
        return false;
    }
    move_focus(event, selection, plan_blockquote_move(&lines, selection.focus, is_backward))
}

fn move_focus(event: &KeyboardEvent, selection: ComposerSelectionOffsets, focus: Option<i32>) -> bool {
    let Some(focus) = focus else { return false };
    event.prevent_default();
    select_composer_range(if event.shift_key() { selection.anchor } else { focus }, focus);
    true
}

fn move_down_from_empty_blockquote_line(editor: &Editor, event: &KeyboardEvent) -> bool {
    let has_modifier = event.alt_key() || event.ctrl_key() || event.meta_key();
    if is_ime_composing(event) || editor.is_composing() || has_modifier {
        return false;
    }
    let ComposerBlockquoteState { scan_text, selection, lines, .. } = get_composer_blockquote_state();
    let Some(selection) = selection.filter(|it| event.shift_key() || it.is_collapsed()) else { return false };
    move_focus(event, selection, plan_blockquote_line_down(&lines, selection.focus, scan_text.len()))
}

pub fn register_composer_blockquote(editor: &Editor, parser_flags: u32) -> Off {
    let weak = || editor.downgrade();
    let insert_line_break = || {
        let editor = weak();
        move || {
            editor.upgrade().is_some_and(|editor| {
                apply_blockquote_plan(&editor, |state, caret| {
                    plan_blockquote_line_break(&state.scan_text, &state.lines, caret, parser_flags)
                })
            })
        }
    };
    let delete_across_marker = |unit: BlockquoteDeleteUnit| {
        let editor = weak();
        move |is_backward: &bool| {
            let is_backward = *is_backward;
            let plan = |state: &ComposerBlockquoteState, caret: i32| {
                let (text, lines) = (&state.scan_text, &state.lines);
                if is_backward {
                    return plan_blockquote_backspace(text, lines, caret, parser_flags);
                }
                plan_blockquote_forward_delete(text, lines, caret, parser_flags)
                    .or_else(|| plan_blockquote_content_start_delete(text, lines, &state.atoms, caret, unit))
            };
            editor.upgrade().is_some_and(|editor| apply_blockquote_plan(&editor, plan))
        }
    };
    let on_key = |f: fn(&Editor, &KeyboardEvent) -> bool| {
        let editor = weak();
        move |event: &KeyboardEvent| editor.upgrade().is_some_and(|editor| f(&editor, event))
    };
    let (line_break, paragraph) = (insert_line_break(), insert_line_break());
    let (paste, drop, insertion, change) = (weak(), weak(), weak(), weak());
    off_all([
        editor.on_command(INSERT_LINE_BREAK, Priority::High, move |stay_before| !stay_before && line_break()),
        editor.on_command(INSERT_PARAGRAPH, Priority::High, move |_| paragraph()),
        editor.on_command(
            DELETE_CHARACTER,
            Priority::Critical,
            delete_across_marker(BlockquoteDeleteUnit::Character),
        ),
        editor.on_command(DELETE_WORD, Priority::Critical, delete_across_marker(BlockquoteDeleteUnit::Word)),
        editor.on_command(DELETE_LINE, Priority::Critical, delete_across_marker(BlockquoteDeleteUnit::Line)),
        editor.on_command(
            KEY_ARROW_LEFT,
            Priority::High,
            on_key(|editor, event| move_across_blockquote_marker(editor, event, true, false)),
        ),
        editor.on_command(
            KEY_ARROW_RIGHT,
            Priority::High,
            on_key(|editor, event| move_across_blockquote_marker(editor, event, false, false)),
        ),
        editor.on_command(KEY_ARROW_DOWN, Priority::High, on_key(move_down_from_empty_blockquote_line)),
        editor.on_command(
            KEY_DOWN,
            Priority::High,
            on_key(|editor, event| {
                is_word_move(event)
                    && move_across_blockquote_marker(editor, event, event.key() == "ArrowLeft", true)
            }),
        ),
        editor.on_command(PASTE, Priority::Low, move |event| {
            let transfer = dom::clipboard(event);
            let Some((transfer, editor)) = transfer.zip(paste.upgrade()) else { return false };
            let text = Wide::from_js(&dom::get_data(&transfer, "text/plain"));
            if !insert_text_into_blockquote(&editor, text, parser_flags) {
                return false;
            }
            update::add_tag(tag::PASTE);
            event.prevent_default();
            true
        }),
        editor.on_command(DROP, Priority::Low, move |event| {
            drop.upgrade().is_some_and(|editor| {
                move_dropped_text_into_blockquote(&editor, event.unchecked_ref(), parser_flags)
            })
        }),
        editor.on_command(CONTROLLED_TEXT_INSERTION, Priority::Low, move |what| {
            let Insertion::Event(event) = what else { return false };
            let Some((transfer, editor)) = event.data_transfer().zip(insertion.upgrade()) else { return false };
            let text = Wide::from_js(&dom::get_data(&transfer, "text/plain"));
            insert_text_into_blockquote(&editor, text, parser_flags)
        }),
        editor.on_command(SELECTION_CHANGE, Priority::High, move |_| {
            if change.upgrade().is_some_and(|editor| !editor.is_composing()) {
                snap_selection_out_of_blockquote_marker();
            }
            false
        }),
    ])
}
