// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/SlashSlotAutocompleteQuery.ts

use super::command_option::CommandChoice;
use super::slash_slot_validation::{strip_leading_sigil, SlashSlotType};
use crate::core::wide::Wide;
use std::rc::Rc;

/// From slashSlots.ts
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlashSlotAutocompleteContext {
    pub command_name: Option<Rc<str>>,
    pub option_name: Rc<str>,
    pub option_type: SlashSlotType,
    pub choices: Rc<[CommandChoice]>,
    pub query: Wide,
}

pub fn normalize_slot_autocomplete_query(context: &SlashSlotAutocompleteContext) -> Wide {
    let query = context.query.trim();
    match context.option_type {
        SlashSlotType::User | SlashSlotType::Role => strip_leading_sigil(&query, '@'),
        SlashSlotType::Channel => strip_leading_sigil(&query, '#'),
        _ => query,
    }
}
