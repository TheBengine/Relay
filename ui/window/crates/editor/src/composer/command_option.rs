// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/devtools/hooks/useCommands.ts

use super::slash_slot_validation::SlashSlotType;
use serde::Serialize;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CommandChoice {
    pub name: Rc<str>,
    pub value: Rc<str>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandOption {
    pub name: Rc<str>,
    pub description: Rc<str>,
    #[serde(rename = "type")]
    pub kind: SlashSlotType,
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allow_empty: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<Rc<[CommandChoice]>>,
}
