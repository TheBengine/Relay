// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/state/E2eeTypes.ts

//! The `e2ee.*` and `protection.*` answers. Only public information: names, device ids, security codes.

use super::flow_types::Tone;
use crate::relay::modals::OpenedBackup;
use serde::Deserialize;
use view::Str;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct E2eeNotice {
    pub device_id: Str,
    pub title: Str,
    pub body: Str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SummaryKind {
    NeedsReview,
    #[serde(other)]
    Other,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Summary {
    pub kind: SummaryKind,
    pub tone: Tone,
    pub title: Str,
    pub description: Str,
    pub can_show_own_code: bool,
}
/// This device.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct OwnDevice {
    pub device_id: Str,
    pub security_code: Option<Str>,
    pub card: Option<Str>,
}
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct History {
    pub archived_bytes: f64,
    pub byte_limit: f64,
    pub segments: u32,
    pub segment_limit: u32,
    pub records: u64,
}
impl History {
    /// 0 to 1, of the bytes or the segments, whichever is nearer its limit.
    pub fn fullness(&self) -> f64 {
        let segments = f64::from(self.segments) / f64::from(self.segment_limit.max(1));
        (self.archived_bytes / self.byte_limit.max(1.0)).max(segments)
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct E2eeStatus {
    pub connected: bool,
    #[serde(default)]
    pub open_mode: bool,
    pub heading: Str,
    #[serde(default)]
    pub summary: Option<Summary>,
    #[serde(default)]
    pub problem: Option<Str>,
    #[serde(default)]
    pub detail: Option<Str>,
    #[serde(default)]
    pub own: Option<OwnDevice>,
    #[serde(default)]
    pub notices: Vec<E2eeNotice>,
    #[serde(default)]
    pub history: Option<History>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct E2eeDevice {
    pub index: u32,
    pub device_id: Str,
    pub security_code: Option<Str>,
    pub label: Str,
    pub tone: Tone,
    pub note: Option<Str>,
    pub verified: bool,
    pub needs_review: bool,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct E2eePerson {
    pub user_id: Str,
    pub name: Str,
    pub label: Str,
    pub tone: Tone,
    pub needs_review: bool,
    /// What the button that shows the devices says.
    pub action: Str,
    pub devices: Vec<E2eeDevice>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RegisteredDevice {
    pub device_id: Str,
    pub security_code: Option<Str>,
    pub current: bool,
    pub label: Str,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Identity {
    pub name: Str,
    pub index: u32,
    pub user_id: Str,
    pub device_id: Str,
    pub security_code: Option<Str>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct E2eeOwnDevices {
    pub own: Vec<RegisteredDevice>,
    pub identities: Vec<Identity>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Open,
    #[serde(other)]
    Protected,
}
/// Whether this person agreed to a community without encryption.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    NeedsDecision,
    Accepted,
    #[serde(other)]
    Protected,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ProtectionState {
    pub level: Level,
    pub revision: i64,
    pub standing: Standing,
    pub owner: bool,
    pub title: Str,
    pub description: Str,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Outcome {
    pub ok: bool,
    pub message: Str,
}
/// Topic `e2ee.backup`: making or opening a history backup.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct BackupEvent {
    pub pending: bool,
    #[serde(default)]
    pub result: Option<Outcome>,
    #[serde(default)]
    pub opened: Option<OpenedBackup>,
}
/// Topic `e2ee.transfer`. The code is shown once, to be typed on the other PC.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TransferState {
    pub available: bool,
    #[serde(default)]
    pub unavailable_reason: Option<Str>,
    #[serde(default)]
    pub code: Option<Str>,
    pub pending: bool,
    pub sending: bool,
    #[serde(default)]
    pub result: Option<Outcome>,
}

/// A security code in groups of eight.
pub fn group_code(code: Option<&Str>) -> Str {
    let Some(code) = code.filter(|code| code.len() == 64 && code.is_ascii()) else { return "Security code unavailable".into() };
    let groups: Vec<&str> = (0..8).map(|at| &code[at * 8..at * 8 + 8]).collect();
    groups.join(" ").into()
}
