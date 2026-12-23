// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/slashSlots.ts

//! A command of the composer: its name and a slot for each of its arguments.

use super::command_option::{CommandChoice, CommandOption};
use super::composer_insert_payload::ComposerInsertPayload;
use super::composer_offsets::{create_composer_insert_node, replace_composer_text};
use super::nodes::composer_command_node::{
    create_composer_command_node, is_composer_command_node, ComposerCommandNode,
};
use super::nodes::slash_optional_hint_node::{
    create_slash_optional_hint_node, is_slash_optional_hint_node, SlashOptionalHintNode,
};
use super::nodes::slash_separator_node::create_slash_separator_node;
use super::nodes::slash_slot_node::*;
use super::slash_command_options::{compute_absent_optional_options, partition_slash_command_options};
use super::slash_slot_autocomplete_query::SlashSlotAutocompleteContext;
use super::slash_slot_persistence::SlashSlotValidity;
use super::slash_slot_validation::SlashSlotType;
use crate::core::mouse::adjacent;
use crate::core::node::{Key, ROOT};
use crate::core::update;
use crate::core::wide::Wide;
use std::rc::Rc;

pub use super::slash_slot_focus::{register_slash_slot_focus, ActiveSlotInfo, SlashCommandComposerState};
pub use super::slash_slot_plugin::register_slash_slot_plugin;

fn create_slot_for_option(option: &CommandOption) -> Key {
    let CommandOption { name, description, kind, required, allow_empty, choices } = option.clone();
    let mut slot = SlashSlotNode::new(name, kind, required, choices.unwrap_or_default(), description);
    slot.allow_empty = allow_empty.unwrap_or(false);
    create_slash_slot_node(slot)
}

pub fn insert_slash_command(name: Wide, options: &[CommandOption], start: i32, end: i32) {
    replace_composer_text(start, end, "");
    let Some(selection) = update::selection() else { return };
    let options = partition_slash_command_options(options);
    let optional_count = options.optional.len();
    let mut nodes = vec![create_composer_command_node(name, options.optional.into())];
    let mut first_slot = None;
    for option in &options.required {
        let slot = create_slot_for_option(option);
        first_slot = first_slot.or(Some(slot));
        nodes.extend([create_slash_separator_node(), slot]);
    }
    let mut optional_anchor = None;
    if optional_count > 0 {
        let anchor = Key::text(" ");
        optional_anchor = Some(anchor);
        nodes.extend([anchor, create_slash_optional_hint_node(optional_count)]);
    }
    selection.insert_nodes(&nodes);
    if let Some(slot) = first_slot {
        select_slash_slot_value_end(slot);
    } else if let Some(anchor) = optional_anchor {
        anchor.select_end();
    }
}

pub(super) fn collect_slots() -> Vec<Key> {
    let blocks = ROOT.children().into_iter().filter(|block| block.is_element());
    blocks.flat_map(Key::children).filter(|child| is_slash_slot_node(*child)).collect()
}

/// The slot the caret stands in, among all of them.
fn current_slot() -> Option<(Vec<Key>, usize, Key)> {
    let current = slash_slot_around(update::selection()?.anchor.key())?;
    let slots = collect_slots();
    let index = slots.iter().position(|slot| *slot == current)?;
    Some((slots, index, current))
}

fn advance_to_next_slot(include_optional_anchor: bool) -> bool {
    let Some((slots, index, current)) = current_slot() else { return false };
    if let Some(next) = slots.get(index + 1) {
        select_slash_slot_value_end(*next);
        return true;
    }
    include_optional_anchor && current.parent().is_some_and(focus_optional_anchor_in_paragraph)
}
pub(super) fn focus_next_slot() -> bool {
    advance_to_next_slot(true)
}

pub(super) fn focus_previous_slot() -> bool {
    let Some(selection) = update::selection() else { return false };
    if collect_slots().is_empty() {
        return false;
    }
    let target = if slash_slot_around(selection.anchor.key()).is_some() {
        current_slot().and_then(|(slots, index, _)| slots.get(index.checked_sub(1)?).copied())
    } else {
        slash_command_paragraph(selection.anchor.key()).and_then(nearest_slot_for_caret)
    };
    target.map(select_slash_slot_value_end).is_some()
}

fn focus_optional_anchor_in_paragraph(paragraph: Key) -> bool {
    let Some(hint) = paragraph.children().into_iter().find(|child| is_slash_optional_hint_node(*child)) else {
        return false;
    };
    let anchor = hint.prev().filter(|previous| previous.is_text()).unwrap_or_else(|| {
        let anchor = Key::text(" ");
        hint.insert_before(anchor);
        anchor
    });
    anchor.select_end();
    true
}

/// True when there is one: the command is not sent.
pub fn focus_first_invalid_slash_slot() -> bool {
    let is_invalid = |node: &Key| {
        let Some(slot) = slash_slot(*node) else { return false };
        if slot.validity == SlashSlotValidity::Invalid {
            return true;
        }
        let is_missing = slot.is_submit_required() && node.text_content().is_empty();
        if is_missing {
            node.change(SlashSlotNode::mark_missing);
        }
        is_missing
    };
    collect_slots().into_iter().find(is_invalid).map(select_slash_slot_value_end).is_some()
}

fn find_command_node(paragraph: Key) -> Option<Key> {
    paragraph.children().into_iter().find(|child| is_composer_command_node(*child))
}

fn paragraph_optionals(paragraph: Key) -> (Rc<[CommandOption]>, Vec<Rc<str>>) {
    let children = paragraph.children().into_iter();
    let present = children.filter_map(slash_slot).map(|slot| slot.option_name).collect();
    let command = find_command_node(paragraph);
    let options = command.and_then(|it| it.with(|command: &ComposerCommandNode| command.optional_options.clone()));
    (options.unwrap_or_default(), present)
}

pub(super) fn reconcile_optional_hint(paragraph: Key) {
    let children = paragraph.children();
    // The last ones count, should there be two.
    let hint = children.iter().rfind(|child| is_slash_optional_hint_node(**child)).copied();
    let command = children.iter().rfind(|child| is_composer_command_node(**child));
    if hint.is_none() && command.is_none() {
        return;
    }
    let (_, present) = paragraph_optionals(paragraph);
    let options = command.and_then(|it| it.with(|command: &ComposerCommandNode| command.optional_options.clone()));
    let remaining = compute_absent_optional_options(&options.unwrap_or_default(), &present).len();
    if remaining == 0 {
        if let Some(hint) = hint {
            let previous = hint.prev();
            hint.remove(false);
            if let Some(blank) = previous.filter(|it| it.is_text() && it.text_content().trim().is_empty()) {
                blank.remove(false);
            }
        }
        return;
    }
    let hint = match hint {
        Some(hint) => {
            if hint.with(|hint: &SlashOptionalHintNode| hint.remaining) != Some(remaining) {
                hint.change(|hint: &mut SlashOptionalHintNode| hint.remaining = remaining);
            }
            hint
        }
        None => {
            let hint = create_slash_optional_hint_node(remaining);
            paragraph.append(&[hint]);
            hint
        }
    };
    if !hint.prev().is_some_and(Key::is_text) {
        hint.insert_before(Key::text(" "));
    }
}

/// The paragraph around the node, when it holds a command.
pub(super) fn slash_command_paragraph(node: Key) -> Option<Key> {
    node.top_level().filter(|top| top.is_element() && find_command_node(*top).is_some())
}

pub(super) fn nearest_slot_for_caret(paragraph: Key) -> Option<Key> {
    let selection = update::selection().filter(|selection| selection.is_collapsed())?;
    let anchor = &selection.anchor;
    for backward in [true, false] {
        if let Some(slot) = adjacent(anchor, backward).filter(|it| is_slash_slot_node(*it)) {
            return Some(slot);
        }
    }
    let caret_index = if anchor.key() == paragraph { anchor.offset() } else { anchor.key().index() };
    let mut candidate = None;
    for (index, child) in paragraph.children().into_iter().enumerate() {
        if is_slash_slot_node(child) && (candidate.is_none() || (index as i32) < caret_index) {
            candidate = Some(child);
        }
    }
    candidate
}

pub(super) fn active_slot() -> Option<Key> {
    let selection = update::selection()?;
    if let Some(slot) = slash_slot_around(selection.anchor.key()) {
        return Some(slot);
    }
    if !selection.is_collapsed() {
        return None;
    }
    empty_slot_beside_caret()
}
pub(super) fn empty_slot_beside_caret() -> Option<Key> {
    let selection = update::selection()?;
    let beside = |backward: bool| adjacent(&selection.anchor, backward);
    let is_empty_slot = |node: &Key| is_slash_slot_node(*node) && node.text_size() == 0;
    beside(true).filter(is_empty_slot).or_else(|| beside(false).filter(is_empty_slot))
}

#[derive(Clone, Debug, PartialEq)]
pub struct SlashSlotChoiceContext {
    pub choices: Rc<[CommandChoice]>,
    pub query: Wide,
}

pub fn get_active_slot_autocomplete_context() -> Option<SlashSlotAutocompleteContext> {
    let node = active_slot()?;
    let slot = slash_slot(node)?;
    if matches!(slot.option_type, SlashSlotType::String | SlashSlotType::Integer | SlashSlotType::Number) {
        return None;
    }
    let query = node.text_content();
    let is_done = slot.validity == SlashSlotValidity::Valid && slot.resolved_wire.is_some();
    if is_done && slot.resolved_display.as_ref() == Some(&query) {
        return None;
    }
    let command = node.parent().and_then(find_command_node).map(|command| command.text_content().text());
    Some(SlashSlotAutocompleteContext {
        command_name: command.map(|name| name.strip_prefix('/').unwrap_or(&name).into()),
        option_name: slot.option_name,
        option_type: slot.option_type,
        choices: slot.choices,
        query,
    })
}

pub fn get_active_slot_choice_context() -> Option<SlashSlotChoiceContext> {
    let context = get_active_slot_autocomplete_context().filter(|it| it.option_type == SlashSlotType::Choice)?;
    (!context.choices.is_empty()).then_some(SlashSlotChoiceContext { choices: context.choices, query: context.query })
}

fn fill_slot(slot: Key, value: Option<Key>, resolved: Option<(Wide, Wide)>) {
    slot.children().into_iter().for_each(|child| child.remove(false));
    if let Some(value) = value {
        slot.append(&[value]);
    }
    slot.change(|slot: &mut SlashSlotNode| match resolved {
        Some((wire, display)) => slot.resolve(Some(wire), display),
        None => {
            slot.resolve(None, Wide::default());
            slot.touched = true;
        }
    });
    select_slash_slot_value_end(slot);
    advance_to_next_slot(false);
}

pub fn apply_slot_choice(name: Wide) {
    if let Some(slot) = active_slot() {
        fill_slot(slot, (!name.is_empty()).then(|| Key::text(name)), None);
    }
}

pub fn apply_slot_payload(payload: &ComposerInsertPayload) {
    let Some(slot) = active_slot() else { return };
    let resolved = match payload {
        ComposerInsertPayload::Mention { wire, display, .. }
        | ComposerInsertPayload::CustomEmoji { wire, display, .. } => Some((wire.clone(), display.clone())),
        _ => None,
    };
    fill_slot(slot, Some(create_composer_insert_node(payload, false)), resolved);
}

#[derive(Clone, Debug, PartialEq)]
pub struct SlashOptionalContext {
    pub options: Vec<CommandOption>,
    pub query: Wide,
}

/// The caret in the text before the hint of what may be added: (hint, text).
pub(super) fn active_optional_hint() -> Option<(Key, Key)> {
    let selection = update::selection().filter(|selection| selection.is_collapsed())?;
    let anchor = Some(selection.anchor.key()).filter(|anchor| anchor.is_text())?;
    let hint = anchor.next().filter(|next| is_slash_optional_hint_node(*next))?;
    Some((hint, anchor))
}

pub fn get_active_optional_context() -> Option<SlashOptionalContext> {
    let (hint, anchor) = active_optional_hint()?;
    let (optionals, present) = paragraph_optionals(hint.parent()?);
    let options = compute_absent_optional_options(&optionals, &present);
    (!options.is_empty()).then(|| SlashOptionalContext { options, query: anchor.text_content().trim() })
}

pub fn apply_optional_choice(option_name: &str) {
    let Some((hint, anchor)) = active_optional_hint() else { return };
    let Some(paragraph) = hint.parent() else { return };
    let (optionals, _) = paragraph_optionals(paragraph);
    let Some(option) = optionals.iter().find(|option| *option.name == *option_name) else { return };
    if anchor.text_content() != " " {
        anchor.set_text(" ");
    }
    let slot = create_slot_for_option(option);
    anchor.insert_before(slot);
    slot.insert_before(create_slash_separator_node());
    select_slash_slot_value_end(slot);
}
