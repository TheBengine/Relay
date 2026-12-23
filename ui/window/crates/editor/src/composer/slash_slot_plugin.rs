// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/slashSlots.ts

//! What keys and typing do in a command, and the checking of its arguments.

use super::composer_ime::is_ime_composing;
use super::composer_typeahead_modifier_guard::{has_modifier, ComposerTypeaheadActiveState};
use super::nodes::composer_command_node::is_composer_command_node;
use super::nodes::slash_optional_hint_node::is_slash_optional_hint_node;
use super::nodes::slash_separator_node::is_slash_separator_node;
use super::nodes::slash_slot_node::*;
use super::nodes::slash_slot_placeholder_node::{create_slash_slot_placeholder_node, is_slash_slot_placeholder_node};
use super::slash_slot_persistence::SlashSlotValidity;
use super::slash_slot_validation::{validate_slot, SlashSlotResolvers, SlashSlotValidationResult};
use super::slash_slots::*;
use crate::core::commands::*;
use crate::core::dom;
use crate::core::editor::Editor;
use crate::core::mouse::adjacent;
use crate::core::node::{Key, ROOT};
use crate::core::selection::Point;
use crate::core::update::{self, tag, UpdateOptions};
use crate::core::wide::Wide;
use std::rc::Rc;
use web_sys::{InputEvent, KeyboardEvent};

fn is_point_at_slot_boundary(slot: Key, point: &Point, at_end: bool) -> bool {
    let (node, offset) = (point.key(), point.offset());
    if !point.is_text() {
        return node == slot && offset == if at_end { slot.size() } else { 0 };
    }
    if slash_slot_around(node) != Some(slot) {
        return false;
    }
    if at_end { offset == node.text_size() && node.next().is_none() } else { offset == 0 && node.prev().is_none() }
}

fn last_required_slot_index(paragraph: Key) -> i32 {
    let is_fixed = |child: &Key| {
        is_composer_command_node(*child) || slash_slot(*child).is_some_and(|slot| slot.required)
    };
    paragraph.children().iter().rposition(is_fixed).unwrap_or(0) as i32
}

fn find_type_target_slot() -> Option<Key> {
    let selection = update::selection().filter(|selection| selection.is_collapsed())?;
    match slash_slot_around(selection.anchor.key()) {
        Some(slot) => (slot.text_size() == 0).then_some(slot),
        None => empty_slot_beside_caret(),
    }
}

fn insert_text_into_slot(slot: Key, text: Wide) {
    let had_text = slot.text_size() > 0;
    slot.write(|_| {});
    for child in slot.children().into_iter().filter(|child| is_slash_slot_placeholder_node(*child)) {
        child.remove(false);
    }
    if had_text {
        select_slash_slot_value_end(slot);
        if let Some(selection) = update::selection() {
            selection.insert_text(text);
        }
        return;
    }
    let node = Key::text(text);
    slot.append(&[node]);
    node.select_end();
}

fn clear_slash_composer() {
    ROOT.clear();
    let paragraph = Key::paragraph();
    ROOT.append(&[paragraph]);
    paragraph.select(None, None);
}

fn remove_optional_slot(slot: Key) {
    let separator = slot.prev();
    let before_separator = separator.and_then(Key::prev);
    slot.remove(false);
    let mut caret_target = separator;
    let is_separator =
        |node: &Key| is_slash_separator_node(*node) || (node.is_text() && node.text_content() == " ");
    if let Some(separator) = separator.filter(is_separator) {
        separator.remove(false);
        caret_target = before_separator;
    }
    match caret_target {
        Some(slot) if is_slash_slot_node(slot) => select_slash_slot_value_end(slot),
        Some(node) if node.is_text() || (node.is_element() && node.is_attached()) => {
            node.select_end();
        }
        _ => {}
    }
}

fn next_optional_slot(slot: Key) -> Option<Key> {
    let stop = |node: &Key| is_slash_slot_node(*node) || is_slash_optional_hint_node(*node);
    let next = slot.next_siblings().into_iter().find(stop)?;
    slash_slot(next).filter(|slot| !slot.required).map(|_| next)
}

/// Backspace and Delete take away whole arguments, or the whole command.
fn handle_slash_structural_delete(event: &KeyboardEvent, backward: bool) -> bool {
    let Some(selection) = update::selection() else { return false };
    let anchor = selection.anchor.key();
    let Some(paragraph) = slash_command_paragraph(anchor) else { return false };
    let slot = slash_slot_around(anchor);
    if !selection.is_collapsed() {
        if slot.is_some() && slot == slash_slot_around(selection.focus.key()) {
            return false;
        }
        event.prevent_default();
        clear_slash_composer();
        return true;
    }
    if let Some((_, blank)) = active_optional_hint() {
        if backward && selection.anchor.offset() > 1 {
            return false;
        }
        event.prevent_default();
        if backward {
            if blank.text_content() != " " {
                blank.set_text(" ");
            }
            focus_previous_slot();
        }
        return true;
    }
    if let Some(slot) = slot {
        if slot.text_size() > 0 && !is_point_at_slot_boundary(slot, &selection.anchor, !backward) {
            return false;
        }
        event.prevent_default();
        if !backward {
            next_optional_slot(slot).into_iter().for_each(remove_optional_slot);
        } else if slash_slot(slot).is_some_and(|slot| slot.required) {
            clear_slash_composer();
        } else {
            remove_optional_slot(slot);
        }
        return true;
    }
    let last_required = last_required_slot_index(paragraph);
    let refuse = || {
        event.prevent_default();
        if backward {
            clear_slash_composer();
        }
        true
    };
    if is_composer_command_node(anchor) || (anchor.is_text() && anchor.index() <= last_required) {
        return refuse();
    }
    let Some(beside) = adjacent(&selection.anchor, backward) else { return false };
    let beside_slot = match is_slash_separator_node(beside) {
        true if backward => beside.prev(),
        true => beside.next(),
        false => Some(beside),
    };
    if let Some((node, slot)) = beside_slot.and_then(|node| Some((node, slash_slot(node)?))) {
        if slot.required {
            return refuse();
        }
        event.prevent_default();
        remove_optional_slot(node);
        return true;
    }
    if is_slash_optional_hint_node(beside) {
        event.prevent_default();
        return true;
    }
    if is_composer_command_node(beside) || beside.index() <= last_required {
        return refuse();
    }
    false
}

fn is_collapsed_at_slot_boundary(event: &KeyboardEvent, at_end: bool) -> bool {
    if is_ime_composing(event) || has_modifier(event) {
        return false;
    }
    let Some(selection) = update::selection().filter(|selection| selection.is_collapsed()) else { return false };
    let slot = slash_slot_around(selection.anchor.key());
    slot.is_some_and(|slot| is_point_at_slot_boundary(slot, &selection.anchor, at_end))
}

fn refuse_line_break_in_slash_command() -> bool {
    update::selection().is_some_and(|selection| slash_command_paragraph(selection.anchor.key()).is_some())
}

/// Checks what stands in the slot.
fn validate(node: Key, resolve: &dyn Fn(&dyn Fn(&SlashSlotResolvers<'_>) -> SlashSlotValidationResult) -> SlashSlotValidationResult) {
    if node.text_size() > 0 {
        for child in node.children().into_iter().filter(|child| is_slash_slot_placeholder_node(*child)) {
            child.remove(false);
        }
    } else if !node.children().into_iter().any(is_slash_slot_placeholder_node) {
        node.append(&[create_slash_slot_placeholder_node()]);
    }
    let Some(slot) = slash_slot(node) else { return };
    let text = node.text_content();
    let shows_resolved = slot.resolved_display.as_ref() == Some(&text);
    if slot.validity == SlashSlotValidity::Valid && slot.resolved_wire.is_some() && shows_resolved {
        return;
    }
    let result = resolve(&|resolvers| {
        let own = SlashSlotResolvers { required: slot.is_submit_required(), choices: Some(&slot.choices), ..*resolvers };
        validate_slot(slot.option_type, &text, &own)
    });
    let touched = slot.touched || !text.is_empty() || (slot.resolved_display.is_some() && !shows_resolved);
    let validity = match (text.is_empty(), result.valid) {
        (false, true) => SlashSlotValidity::Valid,
        (false, false) => SlashSlotValidity::Invalid,
        _ if slot.is_submit_required() && touched => SlashSlotValidity::Invalid,
        _ => SlashSlotValidity::Neutral,
    };
    let wire = result.resolved_wire;
    let mut next = slot.clone();
    next.touched = touched;
    if next.validity != validity {
        next.set_validity(validity);
    }
    next.validation_error = result.error;
    if next.resolved_wire != wire || next.resolved_display != wire.as_ref().map(|_| text.clone()) {
        next.resolve(wire, text.clone());
    }
    let state = |it: &SlashSlotNode| {
        (it.touched, it.validity, it.validation_error, it.resolved_wire.clone(), it.resolved_display.clone())
    };
    if state(&next) != state(&slot) {
        node.set_class(next);
    }
}

/// Typing in a command goes into a slot, wherever the caret stands.
fn before_input(editor: &Editor, event: &InputEvent) -> bool {
    if editor.is_composing() || event.is_composing() {
        return false;
    }
    let data = dom::event_data(event).map(|data| Wide::from_js(&data)).filter(|data| !data.is_empty());
    let is_typing = matches!(event.input_type().as_str(), "insertText" | "insertReplacementText");
    let Some(data) = data.filter(|_| is_typing) else { return false };
    if let Some(target) = find_type_target_slot() {
        event.prevent_default();
        insert_text_into_slot(target, data);
        return true;
    }
    let Some(selection) = update::selection() else { return false };
    let Some(paragraph) = slash_command_paragraph(selection.anchor.key()) else { return false };
    let slot = slash_slot_around(selection.anchor.key());
    if slot.is_some() && slot == slash_slot_around(selection.focus.key()) {
        return false;
    }
    if selection.is_collapsed() && active_optional_hint().is_some() {
        return false;
    }
    event.prevent_default();
    if let Some(slot) = nearest_slot_for_caret(paragraph) {
        insert_text_into_slot(slot, data);
    }
    true
}

/// The slot the caret should stand in, when it stands beside the slots.
fn stray_caret_target() -> Option<Key> {
    let selection = update::selection().filter(|selection| selection.is_collapsed())?;
    let anchor = selection.anchor.key();
    let paragraph = slash_command_paragraph(anchor)?;
    let is_stray = slash_slot_around(anchor).is_none() && active_optional_hint().is_none();
    is_stray.then(|| nearest_slot_for_caret(paragraph))?
}

fn pull_caret_into_slot(editor: &Editor, state: &crate::core::state::State) {
    if editor.is_composing() {
        return;
    }
    let Some(target) = state.read(None, stray_caret_target) else { return };
    let weak = editor.downgrade();
    view::queue_microtask(move || {
        let Some(editor) = weak.upgrade() else { return };
        editor.update_with(UpdateOptions::tag(tag::HISTORY_MERGE), move || {
            if stray_caret_target() == Some(target) {
                select_slash_slot_value_end(target);
            }
        });
    });
}

/// Finds users, channels and roles by what was written.
pub type SlotResolver = view::Callback<String, Option<Rc<str>>>;

#[derive(Clone, Default, PartialEq)]
pub struct SlotResolvers {
    pub resolve_user: Option<SlotResolver>,
    pub resolve_channel: Option<SlotResolver>,
    pub resolve_role: Option<SlotResolver>,
}
impl SlotResolvers {
    fn with<R>(&self, f: impl FnOnce(&SlashSlotResolvers<'_>) -> R) -> R {
        let ask = |resolver: &Option<SlotResolver>| {
            let resolver = resolver.clone();
            move |query: &Wide| resolver.as_ref().and_then(|resolver| resolver.call(query.text()))
        };
        let (user, channel, role) =
            (ask(&self.resolve_user), ask(&self.resolve_channel), ask(&self.resolve_role));
        f(&SlashSlotResolvers {
            resolve_user: self.resolve_user.is_some().then_some(&user as _),
            resolve_channel: self.resolve_channel.is_some().then_some(&channel as _),
            resolve_role: self.resolve_role.is_some().then_some(&role as _),
            ..SlashSlotResolvers::default()
        })
    }
}

pub fn register_slash_slot_plugin(
    editor: &Editor,
    resolvers: impl Fn() -> SlotResolvers + 'static,
    typeahead_active: &ComposerTypeaheadActiveState,
) -> Off {
    let weak = || editor.downgrade();
    let (slots, input, caret) = (weak(), weak(), weak());
    let typeahead_active = typeahead_active.clone();
    let moved = |event: &KeyboardEvent, moved: bool| {
        if moved {
            event.prevent_default();
        }
        moved
    };
    off_all([
        editor.on_transform("slash-slot", move |node| {
            if slots.upgrade().is_some_and(|editor| !editor.is_composing()) {
                validate(node, &|check| resolvers().with(check));
            }
        }),
        editor.on_transform("paragraph", reconcile_optional_hint),
        editor.on_command(KEY_TAB, Priority::High, move |event| {
            let has_modifier = event.alt_key() || event.ctrl_key() || event.meta_key();
            if is_ime_composing(event) || has_modifier || typeahead_active() {
                return false;
            }
            moved(event, if event.shift_key() { focus_previous_slot() } else { focus_next_slot() })
        }),
        editor.on_command(KEY_ARROW_RIGHT, Priority::High, move |event| {
            is_collapsed_at_slot_boundary(event, true) && moved(event, focus_next_slot())
        }),
        editor.on_command(KEY_ARROW_LEFT, Priority::High, |event| {
            if !is_collapsed_at_slot_boundary(event, false) {
                return false;
            }
            event.prevent_default();
            focus_previous_slot();
            true
        }),
        editor.on_command(BEFORE_INPUT, Priority::High, move |event| {
            input.upgrade().is_some_and(|editor| before_input(&editor, event))
        }),
        editor.on_command(INSERT_LINE_BREAK, Priority::High, |_| refuse_line_break_in_slash_command()),
        editor.on_command(INSERT_PARAGRAPH, Priority::High, |_| refuse_line_break_in_slash_command()),
        editor.on_command(KEY_BACKSPACE, Priority::High, |event| handle_slash_structural_delete(event, true)),
        editor.on_command(KEY_DELETE, Priority::High, |event| handle_slash_structural_delete(event, false)),
        editor.on_update(move |update| {
            if let Some(editor) = caret.upgrade() {
                pull_caret_into_slot(&editor, &update.state);
            }
        }),
    ])
}
