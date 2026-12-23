// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalEvents.ts and LexicalUtils.ts

//! What the browser says is being typed: done by the field itself, or left to the browser and read back.

use super::commands::*;
use super::dom::{self, Points};
use super::editor::Editor;
use super::node::{format, Key, Mode};
use super::selection::RangeSel;
use super::text_dom::COMPOSITION_SUFFIX;
use super::update::{self, tag, Active};
use super::wide::Wide;
use super::{dom_selection, mutations};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use web_sys::{CompositionEvent, InputEvent, MouseEvent, Node};

/// How the next text was to look, and where, when the caret was last shown.
struct Noted {
    format: u32,
    style: Rc<str>,
    offset: i32,
    key: Key,
    at: f64,
}

/// The mouse button is held down: the last event of it, and whether the selection was corrected for it.
#[derive(Clone)]
pub(super) struct Drag {
    pub event: MouseEvent,
    pub adjusted: Rc<Cell<bool>>,
}

/// What the browser's events have told so far.
#[derive(Default)]
pub struct InputState {
    noted: RefCell<Option<Noted>>,
    /// Where the field last put the browser's selection, until that is reported back.
    pub(super) shown: RefCell<Option<Points>>,
    pub(super) composed_segmented: Cell<Option<Key>>,
    pub(super) breaks_line: Cell<bool>,
    pub(super) from_mouse_down: Cell<bool>,
    pub(super) last_before_input: Cell<f64>,
    pub(super) last_key: RefCell<Option<String>>,
    pub(super) last_pointer: RefCell<String>,
    pub(super) drag: RefCell<Option<Drag>>,
    /// Text that the browser was left to write, until it says it did.
    pub(super) unprocessed: RefCell<Option<Wide>>,
}

pub(super) fn now() -> f64 {
    view::dom::window().performance().map_or(0.0, |performance| performance.now())
}

impl InputState {
    pub fn reset(&self) {
        self.noted.take();
        self.shown.take();
        self.composed_segmented.take();
        self.breaks_line.take();
        self.from_mouse_down.take();
        self.last_before_input.take();
        self.last_key.take();
        self.last_pointer.take();
        self.drag.take();
        self.unprocessed.take();
    }
    pub fn note_format(&self, selection: &RangeSel) {
        *self.noted.borrow_mut() = Some(Noted {
            format: selection.format(),
            style: selection.style(),
            offset: selection.anchor.offset(),
            key: selection.anchor.key(),
            at: now(),
        });
    }
    pub fn note_shown(&self, points: Points) {
        *self.shown.borrow_mut() = Some(points);
    }
}

/// `$updateCollapsedSelectionFormatStyle`.
pub(super) fn update_caret_format(editor: &Editor, selection: &RangeSel) {
    let anchor = &selection.anchor;
    let time = dom::current_event().map_or_else(now, |event| event.time_stamp());
    let noted = editor.0.input.noted.borrow();
    let recent = noted.as_ref().filter(|it| time < it.at + 200.0);
    if let Some(noted) = recent.filter(|it| anchor.offset() == it.offset && anchor.key() == it.key) {
        look(selection, noted.format, &noted.style);
    } else if anchor.is_text() {
        look(selection, anchor.key().format(), &anchor.key().style());
    } else if editor.is_composing() || !super::node::ROOT.text_content().is_empty() {
        if anchor.key().is_empty() {
            selection.refresh_format(None);
        } else {
            look(selection, selection.format(), &"".into());
        }
    }
}
fn look(selection: &RangeSel, format: u32, style: &Rc<str>) {
    if selection.format() != format || selection.style() != *style {
        selection.set_look(format, style);
        selection.set_dirty(true);
    }
}

fn is_dirty(editor: &Editor, key: Key) -> bool {
    editor.0.dirty_leaves.borrow().contains(&key)
}

/// `$shouldInsertTextAfterOrBeforeTextNode`.
fn belongs_beside(selection: &RangeSel, node: Key) -> bool {
    if node.is_segmented() {
        return true;
    }
    let Some(parent) = node.parent().filter(|_| selection.is_collapsed()) else { return false };
    let (offset, is_token, composing) = (selection.anchor.offset(), node.is_token_or_tab(), node.is_composing());
    if offset == 0 {
        let before = node.prev().is_some_and(|prev| {
            (prev.is_text() || (prev.is_element() && prev.is_inline())) && !prev.can_insert_text_after()
        });
        !node.can_insert_text_before() || (!parent.can_insert_text_before() && !composing) || is_token || before
    } else if offset == node.text_size() {
        !node.can_insert_text_after() || (!parent.can_insert_text_after() && !composing) || is_token
    } else {
        false
    }
}

/// `$shouldPreventDefaultAndInsertText`: the browser would not write it the way the field does.
fn must_write_itself(selection: &RangeSel, target: Option<&Points>, text: &Wide, time: f64, before: bool) -> bool {
    let (anchor, focus) = (&selection.anchor, &selection.focus);
    let node = anchor.key();
    let Some(editor) = Active::editor() else { return true };
    if node != focus.key() || !node.is_text() {
        return true;
    }
    let (size, dirty, composing) = (text.len(), is_dirty(&editor, node), node.is_composing());
    let points = dom::selection().map(|selection| Points::of(&selection));
    let late = !before
        && (editor.0.input.last_before_input.get() < time + 50.0
            || (dirty && size < 2)
            || dom::has_pair_or_emoji(&text.js()) && has_pair(text));
    if (late && anchor.offset() != focus.offset() && !composing) || node.is_token_or_segmented() || (dirty && size > 1)
    {
        return true;
    }
    let anchor_dom = points.as_ref().and_then(|points| points.anchor.clone());
    if let Some(dom) = editor.element_of(node).filter(|_| before && !composing) {
        if anchor_dom != dom::first_text(&dom).map(Node::from) {
            return true;
        }
    }
    if let Some((points, target)) = points.zip(target) {
        let collapsed = target.anchor == target.focus && target.anchor_offset == target.focus_offset;
        if !collapsed || target.anchor != points.anchor || target.anchor_offset != points.anchor_offset {
            return true;
        }
    }
    (!composing && (node.format() != selection.format() || node.style() != selection.style()))
        || belongs_beside(selection, node)
}
fn has_pair(text: &Wide) -> bool {
    text.units().windows(2).any(|pair| (0xD800..0xDC00).contains(&pair[0]) && (0xDC00..0xE000).contains(&pair[1]))
}

/// `$maybeMoveSelectionPastTrailingAcceptanceBoundary`: a suggestion was taken by typing the letter after it.
fn step_past_typed_key(editor: &Editor, inserted: Option<&Wide>) {
    let Some(last) = editor.0.input.last_key.borrow().clone() else { return };
    if inserted.is_none_or(|text| text.len() <= 1) {
        return;
    }
    let wanted = match last.as_str() {
        "Enter" => "\n",
        "Tab" => "\t",
        key if key.encode_utf16().count() == 1 => key,
        _ => return,
    };
    let Some(selection) = update::selection().filter(|selection| selection.is_collapsed()) else { return };
    let (node, offset) = (selection.anchor.key(), selection.anchor.offset());
    if !node.is_text() {
        return;
    }
    let wanted_unit = wanted.encode_utf16().next();
    if node.text_size() != offset {
        if node.text_content().at(offset) == wanted_unit {
            node.select(Some(offset + 1), Some(offset + 1));
        }
        return;
    }
    let next = node.next();
    match wanted {
        "\n" => match next {
            Some(next) if next.is_line_break() => {
                next.select_end();
            }
            Some(_) => {}
            None => {
                let block = node.nearest(|key| key.is_element() && !key.is_inline()).and_then(Key::next);
                if let Some(block) = block.filter(|block| block.is_element()) {
                    block.select_start();
                }
            }
        },
        "\t" => {
            if let Some(tab) = next.filter(|next| next.is::<super::node::Tab>()) {
                tab.select_end();
            }
        }
        _ => {
            if let Some(next) = next.filter(|next| next.is_text() && next.text_content().at(0) == wanted_unit) {
                next.select(Some(1), Some(1));
            }
        }
    }
}

fn target_points(event: &InputEvent) -> Option<Points> {
    let range = dom::target_ranges(event).get(0);
    // A static range answers to the same names as a live one.
    (!range.is_undefined()).then(|| Points::of_range(wasm_bindgen::JsCast::unchecked_ref(&range)))
}
fn data_of(event: &web_sys::Event) -> Option<Wide> {
    dom::event_data(event).map(|data| Wide::from_js(&data))
}
fn plain_text_of(event: &InputEvent) -> Option<Wide> {
    dom::transfer(event).map(|transfer| Wide::from_js(&dom::get_data(&transfer, "text/plain")))
}

pub(super) fn before_input(event: &InputEvent) -> bool {
    let Some(editor) = Active::editor() else { return false };
    let kind = event.input_type();
    let state = &editor.0.input;
    let selection = update::selection();
    if kind == "deleteContentBackward" {
        if selection.is_some() {
            update::set_composition_key(None);
            event.prevent_default();
            editor.dispatch(DELETE_CHARACTER, true);
            return true;
        }
        match update::previous_selection() {
            Some(previous) => update::set_selection(Some(previous.copy())),
            None => return true,
        }
    }
    let Some(selection) = selection else {
        if kind == "historyUndo" || kind == "historyRedo" {
            event.prevent_default();
            editor.dispatch(if kind == "historyUndo" { UNDO } else { REDO }, ());
        }
        return true;
    };
    let unprocessed = state.unprocessed.borrow().clone();
    if let Some(data) = &unprocessed {
        read_written(false, Some(data));
    }
    let target = target_points(event);
    if (!selection.is_dirty() || unprocessed.is_some()) && selection.is_collapsed() && !selection.anchor.key().is_root()
    {
        if let Some(target) = &target {
            selection.apply_dom_range(target);
        }
    }
    state.unprocessed.take();
    if kind == "insertText" || kind == "insertTranspose" {
        write_typed(&editor, event, &selection, target.as_ref());
        state.last_before_input.set(event.time_stamp());
        return true;
    }
    event.prevent_default();
    match kind.as_str() {
        "insertFromYank" | "insertFromDrop" | "insertReplacementText" => {
            editor.dispatch(CONTROLLED_TEXT_INSERTION, Insertion::Event(event.clone()));
            step_past_typed_key(&editor, plain_text_of(event).or_else(|| data_of(event)).as_ref());
        }
        "insertLineBreak" => {
            update::set_composition_key(None);
            state.breaks_line.set(false);
            editor.dispatch(INSERT_LINE_BREAK, false);
        }
        "insertParagraph" => {
            update::set_composition_key(None);
            if state.breaks_line.take() {
                editor.dispatch(INSERT_LINE_BREAK, false);
            } else {
                editor.dispatch(INSERT_PARAGRAPH, ());
            }
        }
        "insertFromPaste" | "insertFromPasteAsQuotation" => {
            editor.dispatch(PASTE, event.clone().into());
        }
        "deleteByDrag" => {
            update::add_tag(tag::SKIP_SELECTION_FOCUS);
            editor.dispatch(REMOVE_TEXT, Some(event.clone()));
        }
        "deleteByCut" => {
            editor.dispatch(REMOVE_TEXT, Some(event.clone()));
        }
        "deleteContent" => {
            editor.dispatch(DELETE_CHARACTER, false);
        }
        "deleteWordBackward" | "deleteWordForward" => {
            editor.dispatch(DELETE_WORD, kind == "deleteWordBackward");
        }
        "deleteHardLineBackward" | "deleteSoftLineBackward" => {
            editor.dispatch(DELETE_LINE, true);
        }
        "deleteContentForward" | "deleteHardLineForward" | "deleteSoftLineForward" => {
            editor.dispatch(DELETE_LINE, false);
        }
        "formatStrikeThrough" => {
            editor.dispatch(FORMAT_TEXT, format::STRIKETHROUGH);
        }
        "formatBold" => {
            editor.dispatch(FORMAT_TEXT, format::BOLD);
        }
        "formatItalic" => {
            editor.dispatch(FORMAT_TEXT, format::ITALIC);
        }
        "formatUnderline" => {
            editor.dispatch(FORMAT_TEXT, format::UNDERLINE);
        }
        "historyUndo" => {
            editor.dispatch(UNDO, ());
        }
        "historyRedo" => {
            editor.dispatch(REDO, ());
        }
        _ => {}
    }
    true
}

fn write_typed(editor: &Editor, event: &InputEvent, selection: &RangeSel, target: Option<&Points>) {
    let Some(data) = data_of(event) else {
        if let Some(text) = plain_text_of(event) {
            event.prevent_default();
            selection.insert_raw_text(&text);
        } else {
            editor.0.input.unprocessed.take();
        }
        return;
    };
    if data == "\n" {
        event.prevent_default();
        editor.dispatch(INSERT_LINE_BREAK, false);
    } else if data == "\n\n" {
        event.prevent_default();
        editor.dispatch(INSERT_PARAGRAPH, ());
    } else if must_write_itself(selection, target, &data, event.time_stamp(), true) {
        event.prevent_default();
        editor.dispatch(CONTROLLED_TEXT_INSERTION, Insertion::Text(data.clone()));
        step_past_typed_key(editor, Some(&data));
    } else {
        *editor.0.input.unprocessed.borrow_mut() = Some(data);
    }
}

pub(super) fn input(event: &InputEvent) -> bool {
    let Some(editor) = Active::editor() else { return false };
    let data = data_of(event);
    let kind = event.input_type();
    let mut done = None;
    if let Some((data, selection)) = data.as_ref().zip(update::selection()) {
        let anchor = selection.anchor.key();
        // An input method that writes without having said it begins, or in a text that is replaced as a whole.
        let is_composition = kind == "insertCompositionText";
        let unannounced = is_composition && (!editor.is_composing() || anchor.is_token_or_segmented());
        let target = target_points(event);
        if !unannounced && must_write_itself(&selection, target.as_ref(), data, event.time_stamp(), false) {
            done = Some(!is_in_dom(&selection, data) && {
                editor.dispatch(CONTROLLED_TEXT_INSERTION, Insertion::Text(data.clone()));
                kind == "insertText"
            });
        }
    }
    if done.is_none() {
        read_written(false, data.as_ref());
    }
    mutations::flush_root(&editor, done == Some(true), false);
    true
}

/// The page already reads as if the text had replaced the selection.
fn is_in_dom(selection: &RangeSel, data: &Wide) -> bool {
    let node = selection.anchor.key();
    let Some(dom) = dom::selection().and_then(|selection| selection.anchor_node()) else { return false };
    let (anchor, focus) = (selection.anchor.offset(), selection.focus.offset());
    let (start, end) = if selection.is_backward() { (anchor, focus) } else { (focus, anchor) };
    let text = node.text_content();
    let wanted = text.head(start).concat(data).concat(&text.tail(start + end));
    let shown = dom::as_text(&dom).map(|dom| Wide::from_js(&dom::text_data(dom)));
    !selection.is_collapsed() && node.is_text() && shown == Some(wanted)
}

pub(super) fn composition_start(_event: &CompositionEvent) -> bool {
    let Some((editor, selection)) = Active::editor().zip(update::selection()) else { return true };
    if editor.is_composing() {
        return true;
    }
    let anchor = &selection.anchor;
    let node = anchor.key();
    update::set_composition_key(Some(node));
    update::add_tag(tag::COMPOSITION_START);
    let is_text = anchor.is_text();
    let offset = anchor.offset();
    let other_look = is_text && (node.format() != selection.format() || node.style() != selection.style());
    let takes_none = is_text
        && (node.is_token_or_segmented()
            || (offset == 0 && !node.can_insert_text_before())
            || (offset == node.text_size() && !node.can_insert_text_after()));
    if !is_text || !selection.is_collapsed() || other_look || takes_none {
        editor.dispatch(CONTROLLED_TEXT_INSERTION, Insertion::Text(COMPOSITION_SUFFIX.into()));
        if let Some(selection) = update::selection() {
            update::set_composition_key(Some(selection.anchor.key()));
        }
    }
    true
}

pub(super) fn composition_end(event: &CompositionEvent) -> bool {
    if let Some(editor) = Active::editor() {
        finish_composition(&editor, data_of(event).as_ref());
        update::add_tag(tag::COMPOSITION_END);
    }
    true
}

fn finish_composition(editor: &Editor, data: Option<&Wide>) {
    let composed = editor.0.composition_key.get();
    update::set_composition_key(None);
    if let Some((key, data)) = composed.zip(data) {
        if data.is_empty() {
            let dom = editor.element_of(key).filter(|_| key.is_text()).and_then(|dom| dom::first_text(&dom));
            if let Some(text) = dom {
                let points = dom::selection().map(|selection| Points::of(&selection));
                let points = points.filter(|points| points.anchor.as_ref() == Some(text.as_ref()));
                let offsets = points.map(|points| (points.anchor_offset, points.focus_offset));
                update_text(key, Wide::from_js(&dom::text_data(&text)), offsets, true);
            }
            return unsegment(editor, composed);
        }
        if data.ends_with("\n") {
            if let Some(selection) = update::selection() {
                selection.anchor.set_place(selection.focus.place());
                editor.dispatch(KEY_ENTER, None);
                return unsegment(editor, composed);
            }
        }
        if key.is_text() && key.is_token_or_segmented() {
            key.mark_dirty();
            let selection = update::selection().filter(|selection| selection.anchor.key() == key);
            let offset = Some(selection.map_or(key.text_size(), |selection| selection.anchor.offset()));
            return key.select(offset, offset).insert_text(data.clone());
        }
    }
    read_written(true, data);
    unsegment(editor, composed);
}

/// `$cleanupComposedSubclass`: a word that was written into is an ordinary text from then on.
fn unsegment(editor: &Editor, composed: Option<Key>) {
    let segmented = editor.0.input.composed_segmented.take();
    let Some(node) = composed.filter(|key| segmented == Some(*key) && key.is_text()) else { return };
    if node.is::<super::node::Text>() || node.is_token_or_segmented() || !node.is_attached() {
        return;
    }
    let selection = update::selection().filter(|selection| selection.anchor.key() == node);
    let plain = Key::text(node.text_content()).set_format(node.format()).set_style(node.style());
    node.replace(plain, false);
    if let Some(selection) = selection {
        let offset = Some(selection.anchor.offset().min(plain.text_size()));
        plain.select(offset, offset);
    }
}

/// `$updateSelectedTextFromDOM`: takes over what stands on the page where the caret is.
fn read_written(composition_ended: bool, data: Option<&Wide>) {
    let Some(native) = dom::selection() else { return };
    let points = Points::of(&native);
    let Some((anchor, editor)) = points.anchor.zip(Active::editor()) else { return };
    let Some(text) = dom::as_text(&anchor) else { return };
    let node = dom::key_near(&anchor, editor.id()).filter(|key| key.is_text());
    let mut text = Wide::from_js(&dom::text_data(text));
    let mut offsets = (points.anchor_offset, points.focus_offset);
    if let Some(data) = data.filter(|data| text == COMPOSITION_SUFFIX && !data.is_empty()) {
        text = data.clone();
        offsets = (data.len(), data.len());
    }
    if let Some(node) = node {
        update_text(node, text, Some(offsets), composition_ended);
    }
}

/// `$updateTextNodeFromDOMContent`.
pub(super) fn update_text(node: Key, text: Wide, offsets: Option<(i32, i32)>, composition_ended: bool) {
    let Some(editor) = Active::editor() else { return };
    let composing = node.is_composing();
    if !node.is_attached() || (!composition_ended && is_dirty(&editor, node)) || (node.is_token() && composing) {
        return;
    }
    let (mut text, mut offsets) = (text, offsets);
    if composing || composition_ended {
        if text.ends_with(COMPOSITION_SUFFIX) {
            text = text.head(text.len() - 1);
        }
        while let Some(at) = text.find(COMPOSITION_SUFFIX, 0).filter(|_| composition_ended) {
            text = text.splice(at, 1, &Wide::default());
            let back = |offset: i32| if offset > at { at.max(offset - 1) } else { offset };
            offsets = offsets.map(|(anchor, focus)| (back(anchor), back(focus)));
        }
    }
    if !composition_ended && text == node.text_content() {
        return;
    }
    let selection = update::selection();
    let set = |node: Key, text: Wide| {
        node.set_text(text);
        if let Some(selection) = &selection {
            selection.clamp_quietly(node);
        }
    };
    if text.is_empty() {
        update::set_composition_key(None);
        set(node, text);
        view::set_timeout(20, move || {
            editor.update(move || {
                if node.is_attached() && node.text_content().is_empty() {
                    node.remove(false);
                }
            })
        });
        return;
    }
    let previous = update::previous_selection();
    let refuses = previous.is_some_and(|previous| {
        let at = |point: &super::selection::Point, offset| point.key() == node && point.offset() == offset;
        let parent_refuses = node.parent().is_some_and(|parent| !parent.can_insert_text_before());
        (parent_refuses && previous.anchor.offset() == 0)
            || (at(&previous.anchor, 0) && !node.can_insert_text_before() && !composing)
            || (at(&previous.focus, node.text_size()) && !node.can_insert_text_after() && !composing)
    });
    if (node.is_token() && !composing) || refuses {
        node.mark_dirty();
        return;
    }
    let Some((selection, (anchor, focus))) = selection.as_ref().zip(offsets) else { return set(node, text) };
    selection.set_text_range(node, anchor, node, focus);
    let mut node = node;
    if node.mode() == Mode::Segmented {
        let plain = Key::text(node.text_content());
        node.replace(plain, false);
        node = plain;
    }
    set(node, text);
}

/// The selection moved on the page.
pub(super) fn selection_changed(editor: &Editor, native: &web_sys::Selection) {
    let points = Points::of(native);
    if let Some(shown) = editor.0.input.shown.take() {
        let inside = |node: &Option<Node>, offset: i32| {
            let text = node.as_ref().and_then(dom::as_text);
            text.is_some_and(|text| offset != 0 && offset != text.length() as i32)
        };
        let same = shown.anchor == points.anchor
            && shown.anchor_offset == points.anchor_offset
            && shown.focus == points.focus
            && shown.focus_offset == points.focus_offset;
        if same && inside(&points.anchor, points.anchor_offset) && inside(&points.focus, points.focus_offset) {
            return;
        }
    }
    editor.update_sync_with(Default::default(), || {
        if !dom_selection::is_within(editor, points.anchor.as_ref(), points.focus.as_ref()) {
            return;
        }
        let drag = editor.0.input.drag.borrow().clone();
        if let Some(drag) = drag.as_ref().filter(|drag| !is_refused_press(&drag.event)) {
            super::mouse::adjust(editor, &drag.event, points.focus.as_ref());
        }
        let adjusted = drag.is_some_and(|drag| drag.adjusted.get());
        let selection = update::selection();
        if let Some(selection) = &selection {
            if selection.is_collapsed() {
                if dom::selection_kind(native) == "Range" && points.anchor == points.focus {
                    selection.set_dirty(true);
                }
                update_caret_format(editor, selection);
            } else {
                common_format(selection, (!adjusted).then_some((points.anchor_offset, points.focus_offset)));
            }
        }
        let force = selection.as_ref().is_some_and(|selection| selection.is_dirty() && !adjusted);
        update::dispatch_selection_change(editor, &selection, force);
    });
}
fn is_refused_press(event: &MouseEvent) -> bool {
    event.type_() == "mousedown" && event.default_prevented()
}

/// What all selected texts have in common.
fn common_format(selection: &RangeSel, offsets: Option<(i32, i32)>) {
    let (anchor, focus) = (&selection.anchor, &selection.focus);
    let (anchor_at, focus_at) = offsets.unwrap_or((anchor.offset(), focus.offset()));
    let ((start, start_at), (end, end_at)) = if selection.is_backward() {
        ((focus.key(), focus_at), (anchor.key(), anchor_at))
    } else {
        ((anchor.key(), anchor_at), (focus.key(), focus_at))
    };
    let nodes = selection.nodes();
    let mut common = None;
    for (at, node) in nodes.iter().copied().enumerate() {
        let size = node.text_size();
        let only_touched = (at == 0 && node == start && start_at == size)
            || (at == nodes.len() - 1 && node == end && end_at == 0);
        if node.is_text() && size != 0 && !only_touched {
            let format = common.unwrap_or(u32::MAX) & node.format();
            common = Some(format);
            if format == 0 {
                break;
            }
        }
    }
    let style = selection.style();
    selection.set_look(common.unwrap_or(0), &style);
}

