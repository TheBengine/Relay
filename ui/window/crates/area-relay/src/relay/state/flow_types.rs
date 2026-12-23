// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/state/FlowTypes.ts

//! What Relay's core says a step of a dialog, or a panel of the settings, consists of.

use serde::Deserialize;
use serde_json::{Map, Value};
use view::Str;

/// `join`, `invite`, `host_setup`, `handover`, `relay_account`, `password_reset`, `sign_in`, `keep_place`.
pub type FlowKind = Str;
pub type Params = Map<String, Value>;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum FlowBlock {
    Text { text: Str },
    Note { text: Str },
    Success { text: Str },
    Error { text: Str },
    Warning { title: Str, text: Str },
    Status { text: Str, #[serde(default)] busy: bool },
    Code { text: Str, #[serde(default)] copy: Option<Str> },
    Progress { value: f64, text: Str },
    Link { text: Str, url: Str },
}

impl FlowBlock {
    /// The `kind` it came with.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Text { .. } => "text",
            Self::Note { .. } => "note",
            Self::Success { .. } => "success",
            Self::Error { .. } => "error",
            Self::Warning { .. } => "warning",
            Self::Status { .. } => "status",
            Self::Code { .. } => "code",
            Self::Progress { .. } => "progress",
            Self::Link { .. } => "link",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FlowOption {
    pub value: Str,
    pub label: Str,
    #[serde(default)]
    pub description: Option<Str>,
    #[serde(default)]
    pub disabled: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TextField {
    pub id: Str,
    pub label: Str,
    #[serde(default)]
    pub value: Str,
    #[serde(default)]
    pub placeholder: Option<Str>,
    #[serde(default)]
    pub max: Option<u32>,
    #[serde(default)]
    pub error: Option<Str>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum FlowField {
    Text(TextField),
    Password(TextField),
    Choice {
        id: Str,
        label: Str,
        value: Str,
        options: Vec<FlowOption>,
        #[serde(default)]
        error: Option<Str>,
    },
    Check {
        id: Str,
        label: Str,
        #[serde(default)]
        description: Option<Str>,
        value: bool,
    },
    Number {
        id: Str,
        label: Str,
        value: f64,
        min: f64,
        max: f64,
        #[serde(default)]
        step: Option<f64>,
        #[serde(default)]
        unit: Option<Str>,
        #[serde(default)]
        default: Option<f64>,
        #[serde(default)]
        disabled: bool,
    },
    Select { id: Str, label: Str, value: Str, options: Vec<FlowOption> },
}

impl FlowField {
    pub fn id(&self) -> &Str {
        match self {
            Self::Text(TextField { id, .. })
            | Self::Password(TextField { id, .. })
            | Self::Choice { id, .. }
            | Self::Check { id, .. }
            | Self::Number { id, .. }
            | Self::Select { id, .. } => id,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FlowVariant {
    Primary,
    Secondary,
    Danger,
}
impl From<FlowVariant> for ui::ButtonVariant {
    fn from(variant: FlowVariant) -> Self {
        match variant {
            FlowVariant::Primary => Self::Primary,
            FlowVariant::Secondary => Self::Secondary,
            FlowVariant::Danger => Self::Danger,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FlowConfirm {
    pub title: Str,
    pub body: Str,
    pub label: Str,
    /// The person types exactly this; the core checks it again.
    #[serde(default)]
    pub typed: Option<Str>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct OpensFlow {
    pub kind: FlowKind,
    #[serde(default)]
    pub params: Option<Params>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FlowAction {
    pub id: Str,
    pub label: Str,
    pub variant: FlowVariant,
    pub enabled: bool,
    /// A Windows prompt or a check that takes a while is running.
    #[serde(default)]
    pub busy: bool,
    #[serde(default)]
    pub confirm: Option<FlowConfirm>,
    /// Opens a dialog instead of acting in place.
    #[serde(default)]
    pub opens_flow: Option<OpensFlow>,
    /// Opens a tab of the user settings instead.
    #[serde(default)]
    pub opens_tab: Option<Str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Good,
    Bad,
    Muted,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RowBadge {
    pub text: Str,
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PanelRow {
    pub id: Str,
    pub title: Str,
    #[serde(default)]
    pub meta: Option<Str>,
    #[serde(default)]
    pub badge: Option<RowBadge>,
    pub actions: Vec<FlowAction>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PanelSection {
    pub id: Str,
    pub title: Str,
    #[serde(default)]
    pub description: Option<Str>,
    #[serde(default)]
    pub advanced: bool,
    pub blocks: Vec<FlowBlock>,
    pub fields: Vec<FlowField>,
    pub actions: Vec<FlowAction>,
    #[serde(default)]
    pub rows: Option<Vec<PanelRow>>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PanelNotice {
    pub title: Str,
    pub text: Str,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PanelView {
    pub sections: Vec<PanelSection>,
    #[serde(default)]
    pub notice: Option<PanelNotice>,
    /// The banner about unsaved changes shows meanwhile.
    #[serde(default)]
    pub dirty: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FlowView {
    pub title: Str,
    #[serde(default)]
    pub step: Option<Str>,
    pub blocks: Vec<FlowBlock>,
    pub fields: Vec<FlowField>,
    pub actions: Vec<FlowAction>,
    #[serde(default)]
    pub confirm_close: Option<Str>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FlowEvent {
    pub flow_id: Str,
    /// None: it has finished.
    pub view: Option<FlowView>,
    /// What a finished dialog hands its opener (`relay_account`: `{login}`).
    #[serde(default)]
    pub done: Option<Params>,
}
