// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/moderation/commands/ReportFlowCommands.ts

use crate::app::endpoints;
use crate::channel::shared_work::LogError;
use base::{Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use serde::{Deserialize, Serialize};
use serde_json::json;

const LOGGER: Logger = Logger::new("ReportFlow");

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ReportFlowOutcome {
    /// `screen`, `submit`, `end` or `link`
    #[serde(rename = "type")]
    pub kind: Str,
    pub screen_id: Option<Str>,
    pub reason: Option<Str>,
    pub notice_id: Option<Str>,
    pub url: Option<Str>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ReportFlowOption {
    pub id: Str,
    pub label: Str,
    pub outcome: ReportFlowOutcome,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ReportFlowChecklistItem {
    pub id: Str,
    pub label: Str,
    pub description: Option<Str>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ReportFlowChecklist {
    pub items: Vec<ReportFlowChecklistItem>,
    pub min_checked: u32,
    pub outcome: ReportFlowOutcome,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ReportFlowScreen {
    pub id: Str,
    pub title: Str,
    pub subtitle: Option<Str>,
    pub urgent: bool,
    pub options: Vec<ReportFlowOption>,
    pub options_heading: Option<Str>,
    pub checklist: Option<ReportFlowChecklist>,
    /// Of a screen with a "Next" button in place of choices.
    pub next_screen_id: Option<Str>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ReportFlowNotice {
    pub id: Str,
    pub title: Str,
    pub body: Str,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ReportFlowResponse {
    pub target_type: Str,
    pub surface: Str,
    pub revision_hash: Str,
    pub locale: Str,
    pub start_screen_id: Str,
    pub guidelines_url: Option<Str>,
    pub screens: Vec<ReportFlowScreen>,
    pub notices: Vec<ReportFlowNotice>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ReportFlowStep {
    pub screen_id: Str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub option_id: Option<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_ids: Option<Vec<Str>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ReportFlowSubmissionTarget {
    Message { channel_id: Id, message_id: Id },
    User { user_id: Id, guild_id: Option<Id> },
    Guild { guild_id: Id, invite_code: Option<Str> },
}

impl ReportFlowSubmissionTarget {
    /// `ReportFlowTargetType`
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Message { .. } => "message",
            Self::User { .. } => "user",
            Self::Guild { .. } => "guild",
        }
    }
}

/// `target_type`: `message`, `user` or `guild`; `surface`: `in_app` or `dsa`.
pub async fn fetch_report_flow(target_type: &str, surface: &str, locale: &str) -> Result<ReportFlowResponse, Error> {
    http::get(endpoints::report_flow(target_type)).query("surface", surface).query("locale", locale).send().await
}

pub async fn submit_report_flow(
    target: &ReportFlowSubmissionTarget,
    flow: &ReportFlowResponse,
    steps: &[ReportFlowStep],
) -> Result<(), Error> {
    let mut body = json!({ "revision_hash": flow.revision_hash, "locale": flow.locale, "steps": steps });
    match target {
        ReportFlowSubmissionTarget::Message { channel_id, message_id } => {
            body["channel_id"] = json!(channel_id);
            body["message_id"] = json!(message_id);
        }
        ReportFlowSubmissionTarget::User { user_id, guild_id } => {
            body["user_id"] = json!(user_id);
            if let Some(guild_id) = guild_id {
                body["guild_id"] = json!(guild_id);
            }
        }
        ReportFlowSubmissionTarget::Guild { guild_id, invite_code } => {
            body["guild_id"] = json!(guild_id);
            if let Some(code) = invite_code.as_ref().filter(|code| !code.is_empty()) {
                body["invite_code"] = json!(code);
            }
        }
    }
    let sent = http::post(endpoints::report_flow_submissions(target.kind())).json(&body).done().await;
    sent.or_log(LOGGER, format!("Failed to submit {} report", target.kind()))
}
