// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/slashSlots.ts

//! Which slot is being filled, for the look of the slots and for the composer around the field.

use super::nodes::slash_slot_node::{slash_slot, SlashSlotNode};
use super::slash_slot_validation::SlashSlotType;
use super::slash_slots::{active_slot, collect_slots};
use crate::core::commands::Off;
use crate::core::editor::Editor;
use crate::core::node::Key;
use crate::core::update::{tag, UpdateOptions};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct ActiveSlotInfo {
    pub node_key: Key,
    pub option_name: Rc<str>,
    pub description: Rc<str>,
    pub required: bool,
    pub option_type: SlashSlotType,
    pub is_required_error: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlashCommandComposerState {
    pub has_slots: bool,
    pub active_slot: Option<ActiveSlotInfo>,
}

fn is_blank(node: Key) -> bool {
    node.text_content().trim().is_empty()
}

fn active_slot_info(node: Key) -> Option<ActiveSlotInfo> {
    let slot = slash_slot(node)?;
    let required = slot.is_submit_required();
    Some(ActiveSlotInfo {
        node_key: node,
        required,
        option_type: slot.option_type,
        is_required_error: required && slot.touched && is_blank(node),
        option_name: slot.option_name,
        description: slot.description,
    })
}

pub fn register_slash_slot_focus(editor: &Editor, tell: impl Fn(SlashCommandComposerState) + 'static) -> Off {
    let previous_active: Cell<Option<Key>> = Cell::new(None);
    let reported = RefCell::new(SlashCommandComposerState::default());
    let weak = editor.downgrade();
    editor.on_update(move |update| {
        let Some(editor) = weak.upgrade() else { return };
        let (next, active, left_empty) = update.state.read(None, || {
            let (slots, active) = (collect_slots(), active_slot());
            for slot in &slots {
                let Some(element) = editor.element_of(*slot) else { continue };
                let _ = match Some(*slot) == active {
                    true => element.set_attribute("data-slot-focused", "true"),
                    false => element.remove_attribute("data-slot-focused"),
                };
            }
            let left = previous_active.get().filter(|left| Some(*left) != active && slots.contains(left));
            let left_empty = left.filter(|left| {
                slash_slot(*left).is_some_and(|it| it.is_submit_required() && !it.touched) && is_blank(*left)
            });
            let active_slot = active.and_then(active_slot_info);
            (SlashCommandComposerState { has_slots: !slots.is_empty(), active_slot }, active, left_empty)
        });
        previous_active.set(active);
        if let Some(key) = left_empty {
            mark_left_empty(&editor, key);
        }
        if *reported.borrow() != next {
            reported.replace(next.clone());
            tell(next);
        }
    })
}

/// A required argument that was left without a value is shown as missing.
fn mark_left_empty(editor: &Editor, key: Key) {
    let weak = editor.downgrade();
    view::queue_microtask(move || {
        let Some(editor) = weak.upgrade() else { return };
        editor.update_with(UpdateOptions::tag(tag::HISTORY_MERGE), move || {
            let is_required = slash_slot(key).is_some_and(|slot| slot.is_submit_required());
            if is_required && active_slot() != Some(key) && is_blank(key) {
                key.change(SlashSlotNode::mark_missing);
            }
        });
    });
}
