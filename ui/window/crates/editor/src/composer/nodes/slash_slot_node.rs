// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/nodes/SlashSlotNode.ts

use super::slash_slot_placeholder_node::{create_slash_slot_placeholder_node, is_slash_slot_placeholder_node};
use crate::composer::command_option::CommandChoice;
use crate::composer::slash_slot_persistence::SlashSlotValidity;
use crate::composer::slash_slot_validation::{SlashSlotType, SlashSlotValidationError};
use crate::core::node::{Class, Key, NodeData, Shape};
use crate::core::theme;
use crate::core::wide::Wide;
use base::tr;
use css::LexicalMessageComposer as styles;
use std::rc::Rc;
use web_sys::HtmlElement;

fn option_type_label(kind: SlashSlotType) -> &'static str {
    match kind {
        SlashSlotType::String => "Text",
        SlashSlotType::User => "User",
        SlashSlotType::Channel => "Channel",
        SlashSlotType::Role => "Role",
        SlashSlotType::Integer => "Integer",
        SlashSlotType::Number => "Number",
        SlashSlotType::Boolean => "True or false",
        SlashSlotType::Choice => "Choice",
    }
}

fn validation_error_text(error: SlashSlotValidationError) -> &'static str {
    match error {
        SlashSlotValidationError::Required => "Required value missing",
        SlashSlotValidationError::UnknownUser => "Unknown user",
        SlashSlotValidationError::UnknownRole => "Unknown role",
        SlashSlotValidationError::UnknownChannel => "Unknown channel",
        SlashSlotValidationError::NotAnInteger => "Not a whole number",
        SlashSlotValidationError::NotANumber => "Not a number",
        SlashSlotValidationError::NotABoolean => "Not true or false",
        SlashSlotValidationError::InvalidChoice => "Not one of the choices",
    }
}

/// The place for one argument of a command.
#[derive(Clone, Debug)]
pub struct SlashSlotNode {
    pub option_name: Rc<str>,
    pub option_type: SlashSlotType,
    pub required: bool,
    pub description: Rc<str>,
    pub choices: Rc<[CommandChoice]>,
    pub validity: SlashSlotValidity,
    pub validation_error: Option<SlashSlotValidationError>,
    pub touched: bool,
    pub resolved_wire: Option<Wide>,
    pub resolved_display: Option<Wide>,
    pub allow_empty: bool,
}

impl SlashSlotNode {
    pub fn new(
        option_name: Rc<str>,
        option_type: SlashSlotType,
        required: bool,
        choices: Rc<[CommandChoice]>,
        description: Rc<str>,
    ) -> Self {
        Self {
            option_name,
            option_type,
            required,
            description,
            choices,
            validity: SlashSlotValidity::Neutral,
            validation_error: None,
            touched: false,
            resolved_wire: None,
            resolved_display: None,
            allow_empty: false,
        }
    }
    pub fn is_submit_required(&self) -> bool {
        self.required && !self.allow_empty
    }
    pub fn set_validity(&mut self, validity: SlashSlotValidity) {
        self.validity = validity;
        self.touched |= validity != SlashSlotValidity::Neutral;
    }
    /// `setResolvedWire`: `display` is what stands in the slot.
    pub fn resolve(&mut self, wire: Option<Wide>, display: Wide) {
        self.resolved_display = wire.as_ref().map(|_| display);
        if wire.is_some() {
            self.validity = SlashSlotValidity::Valid;
            self.validation_error = None;
            self.touched = true;
        }
        self.resolved_wire = wire;
    }
    /// Left empty though it must be filled.
    pub fn mark_missing(&mut self) {
        self.touched = true;
        self.set_validity(SlashSlotValidity::Invalid);
        self.validation_error = Some(SlashSlotValidationError::Required);
        self.resolve(None, Wide::default());
    }

    pub fn accessible_label(&self) -> String {
        let (name, kind) = (&*self.option_name, option_type_label(self.option_type));
        if self.required {
            tr!("{optionName}, required {optionType} option", optionName = name, optionType = kind).to_string()
        } else {
            tr!("{optionName}, optional {optionType} option", optionName = name, optionType = kind).to_string()
        }
    }
    pub fn accessible_description(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if !self.description.is_empty() {
            parts.push(self.description.to_string());
        }
        if !self.choices.is_empty() {
            let names: Vec<&str> = self.choices.iter().map(|choice| &*choice.name).collect();
            parts.push(format!("Choices: {}", names.join(", ")));
        }
        if let Some(error) = self.validation_error.filter(|_| self.validity == SlashSlotValidity::Invalid) {
            parts.push(format!("Invalid: {}", validation_error_text(error)));
        }
        parts.join(". ")
    }

    fn apply_dataset(&self, element: &HtmlElement) {
        let set = |name: &str, value: &str| {
            let _ = element.set_attribute(name, value);
        };
        let truth = |value: bool| if value { "true" } else { "false" };
        set("data-slot-name", &self.option_name);
        set("data-slot-validity", self.validity.as_str());
        set("data-slot-required", truth(self.required));
        set("data-slot-type", self.option_type.as_str());
        set("data-slot-error", self.validation_error.map_or("", SlashSlotValidationError::as_str));
        set("role", "group");
        set("aria-label", &self.accessible_label());
        let guidance = self.accessible_description();
        if guidance.is_empty() {
            let _ = element.remove_attribute("aria-description");
        } else {
            set("aria-description", &guidance);
        }
        set("aria-invalid", truth(self.validity == SlashSlotValidity::Invalid));
    }
}

impl Class for SlashSlotNode {
    fn kind(&self) -> &'static str {
        "slash-slot"
    }
    fn shape(&self) -> Shape {
        Shape::Element
    }
    fn is_inline(&self) -> bool {
        true
    }
    fn create_dom(&self, _node: &NodeData) -> HtmlElement {
        let span = theme::element("span");
        span.set_class_name(styles::slashSlot);
        span.set_spellcheck(false);
        let _ = span.set_attribute("data-lexical-composer-slot", "true");
        self.apply_dataset(&span);
        span
    }
    fn update_dom(&self, _node: &NodeData, prev: &NodeData, dom: &HtmlElement) -> bool {
        let same = prev.class_as::<SlashSlotNode>().is_some_and(|prev| {
            prev.option_name == self.option_name
                && prev.option_type == self.option_type
                && prev.validity == self.validity
                && prev.validation_error == self.validation_error
                && prev.required == self.required
                && prev.description == self.description
                && prev.choices == self.choices
        });
        if !same {
            self.apply_dataset(dom);
        }
        false
    }
}

pub fn create_slash_slot_node(slot: SlashSlotNode) -> Key {
    Key::create_element(slot)
}
pub fn is_slash_slot_node(node: Key) -> bool {
    node.is::<SlashSlotNode>()
}
pub fn slash_slot(node: Key) -> Option<SlashSlotNode> {
    node.with(SlashSlotNode::clone)
}
pub fn slash_slot_around(node: Key) -> Option<Key> {
    node.nearest(is_slash_slot_node)
}
pub fn slash_slot_wire_text(node: Key) -> Wide {
    let text = node.text_content();
    let resolved = slash_slot(node).filter(|slot| slot.resolved_display.as_ref() == Some(&text));
    resolved.and_then(|slot| slot.resolved_wire).filter(|wire| !wire.is_empty()).unwrap_or(text)
}

pub fn select_slash_slot_value_end(node: Key) {
    if node.text_size() > 0 {
        node.select_end();
    } else {
        ensure_placeholder(node).select(Some(0), Some(0));
    }
}

fn ensure_placeholder(node: Key) -> Key {
    // A step of its own in the history, also when nothing is missing.
    node.mark_dirty();
    let mut placeholder = None;
    for child in node.children() {
        if placeholder.is_none() && is_slash_slot_placeholder_node(child) {
            placeholder = Some(child);
        } else {
            child.remove(false);
        }
    }
    placeholder.unwrap_or_else(|| {
        let made = create_slash_slot_placeholder_node();
        node.append(&[made]);
        made
    })
}
