//! Fluxer's report flow, answered with Relay's report.
//!
//! The flow is two screens: why, then whether to share the message with the
//! community's moderators. In an encrypted community the host cannot read
//! messages, so a message is only sent along when the reporter chooses so
//! (Relay's `share_evidence`).
use serde_json::{json, Value};

pub const REVISION: &str = "relay-report-flow-1";

pub const REASONS: [(&str, &str); 5] = [
    ("spam", "Spam or scam"),
    ("harassment", "Harassment or bullying"),
    ("hate", "Hateful or violent content"),
    ("sexual", "Sexual content that does not belong here"),
    ("other", "Something else"),
];

fn outcome(kind: &str, screen: Option<&str>, reason: Option<&str>) -> Value {
    json!({"type": kind, "screen_id": screen, "reason": reason, "notice_id": null, "url": null})
}

/// `GET /reports/flows/{target_type}`.
pub fn flow(target_type: &str, encrypted: bool) -> Value {
    let message = target_type == "message";
    let mut screens = vec![json!({
        "id": "reason",
        "title": "Why are you reporting this?",
        "subtitle": "The community's moderators get the report and see your name.",
        "urgent": false,
        "options": REASONS.iter().map(|(id, label)| json!({
            "id": id,
            "label": label,
            "outcome": if message {
                outcome("screen", Some("share"), None)
            } else {
                outcome("submit", None, Some(id))
            },
        })).collect::<Vec<_>>(),
        "options_heading": null,
        "checklist": null,
        "next_screen_id": null,
    })];
    if message {
        let subtitle = if encrypted {
            "This community is end-to-end encrypted. Moderators can only read the message if you share it. Other conversations stay encrypted."
        } else {
            "Moderators can read messages in this community."
        };
        screens.push(json!({
            "id": "share",
            "title": "Share the message with moderators?",
            "subtitle": subtitle,
            "urgent": false,
            "options": [
                {"id": "share", "label": "Share this message", "outcome": outcome("submit", None, Some("share"))},
                {"id": "keep", "label": "Report without the message", "outcome": outcome("submit", None, Some("keep"))},
            ],
            "options_heading": null,
            "checklist": null,
            "next_screen_id": null,
        }));
    }
    json!({
        "target_type": target_type,
        "surface": "in_app",
        "revision_hash": REVISION,
        "locale": "en-US",
        "start_screen_id": "reason",
        "guidelines_url": null,
        "screens": screens,
        "notices": [],
    })
}

/// The reason id and the share choice from the submitted steps.
pub fn answers(body: &Value) -> Option<(String, bool)> {
    let steps = body["steps"].as_array()?;
    let option = |screen: &str| {
        steps
            .iter()
            .find(|s| s["screen_id"] == screen)
            .and_then(|s| s["option_id"].as_str())
    };
    let reason = option("reason")?;
    let label = REASONS.iter().find(|(id, _)| *id == reason)?.1;
    Some((label.to_owned(), option("share") == Some("share")))
}
