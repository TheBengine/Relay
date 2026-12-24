// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/state/FlowTypes.ts, the part that is drawn.

use view::Str;

/// A piece of a step or a panel, as the client describes it.
#[derive(Clone, PartialEq, Debug)]
pub enum FlowBlock {
    Text(Str),
    Note(Str),
    Success(Str),
    Error(Str),
    Warning { title: Str, text: Str },
    Status { text: Str, busy: bool },
    Code { text: Str, copy: Option<Str> },
    Progress { value: f64, text: Str },
    Link { text: Str, url: Str },
    Qr { data: Str, label: Str },
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct FlowOption {
    pub value: Str,
    pub label: Str,
    pub description: Option<Str>,
    pub disabled: bool,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct FlowText {
    pub value: Str,
    pub placeholder: Option<Str>,
    pub max: Option<u32>,
    pub error: Option<Str>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct FlowNumber {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: Option<f64>,
    pub unit: Option<Str>,
    pub default: Option<f64>,
    pub disabled: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct FlowField {
    pub id: Str,
    pub label: Str,
    pub kind: FlowFieldKind,
}

#[derive(Clone, PartialEq, Debug)]
pub enum FlowFieldKind {
    Text(FlowText),
    Password(FlowText),
    Choice { value: Str, options: Vec<FlowOption>, error: Option<Str> },
    Check { description: Option<Str>, value: bool },
    Number(FlowNumber),
    Select { value: Str, options: Vec<FlowOption> },
}

/// What was put in a field.
#[derive(Clone, PartialEq, Debug)]
pub enum FlowValue {
    Text(Str),
    Bool(bool),
    Number(f64),
}
