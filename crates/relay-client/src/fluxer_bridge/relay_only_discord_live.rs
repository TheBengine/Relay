//! "Live calls in Discord" (capability `discord-live-v1`), a section of the
//! Discord panel: the egui `discord_live_ui.rs` page in relay-web. While
//! someone is in the shared room, one message in a Discord channel says the
//! call is live; the host posts it by webhook or by its bot.
//!
//! The host answers every route (`GET`/`PATCH /api/discord/live`,
//! `PUT`/`DELETE /api/discord/live/webhook`) with the same view, and checks
//! every value itself; this side only keeps the draft and says what is
//! missing. The webhook URL is a credential: it is typed on the page, kept in
//! a zeroizing buffer, sent once to the host and never shown again.
//!
//! `Settings` has the field names of `relay_protocol::discord_live::
//! DiscordLiveSettings` (unknown fields ignored), so it reads hosts of any
//! version; it can become that type once both are on main.

use crate::relay_web::panel::{Action, Block, Choice, Field, Section, Variant};
use relay_protocol::discord::snowflake;
use relay_protocol::Bootstrap;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use zeroize::{Zeroize, Zeroizing};

pub(super) const CAPABILITY: &str = "discord-live-v1";
pub(super) const PATH: &str = "/api/discord/live";
pub(super) const WEBHOOK_PATH: &str = "/api/discord/live/webhook";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    /// "off", "webhook" or "bot".
    pub carrier: String,
    pub room_id: Option<String>,
    pub label: String,
    pub join_text: String,
    /// "en" or "da".
    pub language: String,
    pub link_enabled: bool,
    pub link_server: String,
    pub voice_status_channel_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(super) struct View {
    pub settings: Settings,
    pub status: String,
    pub voice_status: String,
    pub webhook_saved: bool,
    #[allow(dead_code)]
    pub bot_ready: bool,
    pub preview: Option<String>,
}

#[derive(Default)]
pub(super) struct Live {
    pub view: Option<View>,
    pub draft: Option<Settings>,
    pub webhook: Zeroizing<String>,
}

impl Live {
    pub(super) fn dirty(&self) -> bool {
        matches!((&self.view, &self.draft), (Some(view), Some(draft)) if *draft != view.settings)
    }

    /// The answer to any of the four routes.
    pub(super) fn answered(&mut self, data: &Value, replace_draft: bool) -> Result<(), String> {
        let view: View = serde_json::from_value(data.clone()).map_err(|_| "The server's answer could not be read.".to_owned())?;
        if replace_draft || self.draft.is_none() {
            self.draft = Some(view.settings.clone());
        }
        self.view = Some(view);
        Ok(())
    }
}

/// What the host's announcer is doing, in words an admin can act on (egui).
pub(super) fn status_text(status: &str) -> &'static str {
    match status {
        "idle" => "Ready · a message appears when someone joins the room",
        "live" => "Live · the message is in Discord now",
        "needs_webhook" => "Setup needed · paste the webhook URL below",
        "needs_bot" => "Setup needed · save the bot token on the host, and the Discord server ID and text channel ID below",
        "needs_permission" => "The bot needs View Channel and Send Messages in the Discord text channel",
        "wrong_channel" => "Choose a text channel in the configured Discord server",
        "webhook_gone" => "Discord says this webhook no longer exists · paste a new webhook URL",
        "connection_failed" => "Discord did not answer · Relay tries again at the next call",
        "message_removed" => "Someone removed the message in Discord · it comes back at the next call",
        "maybe_left" => "A message may be left in Discord · delete it there by hand",
        _ => "Live announcements are off",
    }
}

fn voice_text(status: &str) -> Option<&'static str> {
    match status {
        "ok" => Some("The Discord voice channel shows the live count"),
        "needs_permission" => Some("For the voice channel status the bot needs Manage Channels and Set Voice Channel Status"),
        "failed" => Some("Discord did not accept the voice channel status · the message still works"),
        _ => None,
    }
}

/// Extra bot permissions the announcer needs in the install link.
pub(super) fn bot_permissions(draft: Option<&Settings>) -> u64 {
    let Some(live) = draft.filter(|l| l.carrier == "bot") else {
        return 0;
    };
    // View Channel, Send Messages; Manage Channels and Set Voice Channel Status.
    let mut bits = (1 << 10) | (1 << 11);
    if live.voice_status_channel_id.is_some() {
        bits |= (1 << 4) | (1 << 48);
    }
    bits
}

/// What is still missing before saving; the host checks the rest (a public
/// room, an internet address for the link) and says so if it refuses.
pub(super) fn problem(draft: &Settings) -> Option<&'static str> {
    let on = draft.carrier != "off" && !draft.carrier.is_empty();
    if on && (draft.room_id.is_none() || draft.label.trim().is_empty()) {
        return Some("Choose a room and a name for the call.");
    }
    if draft.voice_status_channel_id.as_deref().is_some_and(|id| snowflake(id).is_none()) {
        return Some("The voice channel ID is digits only.");
    }
    if draft.link_enabled && draft.link_server.trim().is_empty() {
        return Some("With the link on, add a server address people on the internet can reach.");
    }
    None
}

fn option(value: &str, label: &str) -> Choice {
    Choice { value: value.into(), label: label.into(), description: None, disabled: false }
}

fn text(id: &str, label: &str, value: &str, placeholder: &str, max: u32) -> Field {
    Field::Text { id: id.into(), label: label.into(), value: value.into(), placeholder: Some(placeholder.into()), max: Some(max), error: None }
}

/// The sections, below /relay's. `busy`: a live request is on its way.
pub(super) fn sections(bootstrap: &Bootstrap, live: &Live, busy: bool) -> Vec<Section> {
    let mut top = Section::new(
        "relay-discord-live",
        "Live calls in Discord",
        Some("While someone is in the shared room, one message in a Discord channel says the call is live, with the number of people. It disappears a minute after the room is empty. Off by default; no names are shared."),
    );
    let (Some(view), Some(draft)) = (&live.view, &live.draft) else {
        top.blocks.push(Block::Status { text: "Loading…".into(), busy });
        return vec![top];
    };
    let status = if view.status.is_empty() { "off" } else { view.status.as_str() };
    if status == "live" || status == "idle" {
        top.blocks.push(Block::Success { text: status_text(status).into() });
    } else {
        top.blocks.push(Block::Text { text: status_text(status).into() });
    }
    if let Some(text) = voice_text(&view.voice_status) {
        top.blocks.push(Block::Note { text: text.into() });
    }
    let carrier = if draft.carrier.is_empty() { "off" } else { draft.carrier.as_str() };
    top.fields.push(Field::Choice {
        id: "live_carrier".into(),
        label: "Post with".into(),
        value: carrier.into(),
        options: vec![option("off", "Off"), option("webhook", "Webhook (easiest)"), option("bot", "Discord bot")],
        error: None,
    });
    let mut sections = vec![top];

    if carrier == "webhook" {
        let mut hook = Section::new("relay-discord-live-webhook", "Webhook", None);
        hook.blocks.push(Block::Note {
            text: "In Discord: channel settings, Integrations, Webhooks, New Webhook, Copy Webhook URL. Anyone with this URL can post in that channel, so Relay keeps it on the host and never shows it again.".into(),
        });
        hook.blocks.push(Block::Text { text: if view.webhook_saved { "A webhook URL is saved on the host" } else { "No webhook URL saved" }.into() });
        hook.fields.push(Field::Password {
            id: "live_webhook".into(),
            label: "Webhook URL".into(),
            value: String::new(),
            placeholder: Some("Paste the webhook URL from Discord".into()),
            max: Some(400),
            error: None,
        });
        hook.actions.push(Action::new("live_webhook_save", "Save webhook URL", Variant::Primary).enabled(!busy && !live.webhook.trim().is_empty()));
        hook.actions.push(
            Action::new("live_webhook_remove", "Remove webhook URL", Variant::Secondary)
                .enabled(!busy && view.webhook_saved)
                .confirm("Remove the webhook URL?", "Live messages stop until a webhook URL is saved again.", "Remove", None),
        );
        sections.push(hook);
    }

    let mut settings = Section::new("relay-discord-live-settings", "The live message", None);
    if carrier == "bot" {
        settings.blocks.push(Block::Note {
            text: "Uses the bot token saved on the host and the Discord server ID and text channel ID above. Install the app again with the link above so it gets the rights to post.".into(),
        });
    }
    let mut rooms = vec![option("", "None")];
    rooms.extend(
        bootstrap
            .channels
            .iter()
            .filter(|c| c.kind == "voice" && c.visibility == "public" && c.voice_parent_id.is_none() && !bootstrap.conversations.iter().any(|t| t.channel_id == c.id))
            .map(|c| option(&c.id, &c.name)),
    );
    settings.fields.push(Field::Select { id: "live_room_id".into(), label: "Shared voice room".into(), value: draft.room_id.clone().unwrap_or_default(), options: rooms });
    settings.fields.push(text("live_label", "Name of the call", &draft.label, "e.g. Friday games", 80));
    settings.fields.push(text("live_join_text", "Extra text (optional)", &draft.join_text, "e.g. New here? Download Relay first.", 700));
    settings.fields.push(Field::Choice {
        id: "live_language".into(),
        label: "Language in Discord".into(),
        value: if draft.language == "da" { "da" } else { "en" }.into(),
        options: vec![option("en", "English"), option("da", "Dansk")],
        error: None,
    });
    settings.fields.push(Field::Check {
        id: "live_link_enabled".into(),
        label: "Add a “Join in Relay” link".into(),
        description: draft.link_enabled.then(|| {
            "Everyone who can read that Discord channel can join this server while a call is live. Each call gets its own invitation for up to 25 people, which stops working 30 minutes after the call. People who join this way are trusted on first use, not marked Verified.".into()
        }),
        value: draft.link_enabled,
    });
    if draft.link_enabled {
        settings.fields.push(text("live_link_server", "Server address in the link", &draft.link_server, "https://relay.example.org", 200));
        settings.blocks.push(Block::Note {
            text: "Use an address people on the internet can reach. A home network, Tailscale or this-PC address does not work from Discord.".into(),
        });
    }
    if carrier == "bot" {
        settings.fields.push(text(
            "live_voice_status_channel_id",
            "Discord voice channel status (optional)",
            draft.voice_status_channel_id.as_deref().unwrap_or_default(),
            "Discord voice channel ID",
            20,
        ));
        settings.blocks.push(Block::Note {
            text: "Shows “🔴 Live on Relay · 3 people” under a Discord voice channel during the call. The bot then also needs Manage Channels.".into(),
        });
    }
    let dirty = live.dirty();
    if dirty {
        if let Some(problem) = problem(draft) {
            settings.blocks.push(Block::Warning { title: "Before saving".into(), text: problem.into() });
        }
    }
    settings.actions.push(Action::new("live_discard", "Reset", Variant::Secondary).enabled(dirty && !busy));
    settings.actions.push(Action::new("live_save", "Save changes", Variant::Primary).enabled(dirty && !busy && problem(draft).is_none()));
    sections.push(settings);

    if let Some(preview) = &view.preview {
        let mut shown = Section::new("relay-discord-live-preview", "Preview of the live message", None);
        shown.blocks.push(Block::Code { text: preview.clone(), copy: None });
        sections.push(shown);
    }
    sections
}

/// A typed value. Returns false for a field that is not this section's.
pub(super) fn input(live: &mut Live, field: &str, value: &Value) -> Result<bool, String> {
    if field == "live_webhook" {
        live.webhook.zeroize();
        live.webhook.push_str(value.as_str().unwrap_or_default());
        return Ok(true);
    }
    if !field.starts_with("live_") {
        return Ok(false);
    }
    let draft = live.draft.as_mut().ok_or_else(|| "The live settings are not loaded.".to_owned())?;
    let text = value.as_str().unwrap_or_default();
    let limited = |max: usize| text.chars().take(max).collect::<String>();
    match field {
        "live_carrier" if matches!(text, "off" | "webhook" | "bot") => draft.carrier = text.into(),
        "live_room_id" => draft.room_id = (!text.is_empty()).then(|| text.to_owned()),
        "live_label" => draft.label = limited(80),
        "live_join_text" => draft.join_text = limited(700),
        "live_language" if matches!(text, "en" | "da") => draft.language = text.into(),
        "live_link_enabled" => draft.link_enabled = value.as_bool().unwrap_or(false),
        "live_link_server" => draft.link_server = limited(200),
        "live_voice_status_channel_id" => {
            let id = limited(20);
            draft.voice_status_channel_id = (!id.trim().is_empty()).then(|| id.trim().to_owned());
        }
        _ => return Err("Unknown setting.".into()),
    }
    Ok(true)
}

/// The request a button sends: (method is PATCH/PUT/DELETE, path, body).
pub(super) enum Request {
    Save(Value),
    SaveWebhook(Value),
    RemoveWebhook,
}

/// A button of this section; `None` for a button that is not its own.
pub(super) fn action(live: &mut Live, action: &str) -> Option<Result<Option<Request>, String>> {
    Some(match action {
        "live_discard" => {
            live.draft = live.view.as_ref().map(|view| view.settings.clone());
            Ok(None)
        }
        "live_save" => match &live.draft {
            Some(draft) => match problem(draft) {
                Some(problem) => Err(problem.into()),
                None => Ok(Some(Request::Save(json!(draft)))),
            },
            None => Err("The live settings are not loaded.".into()),
        },
        "live_webhook_save" if !live.webhook.trim().is_empty() => {
            // Sent once; the buffer is wiped as it goes.
            let url = std::mem::take(&mut live.webhook);
            Ok(Some(Request::SaveWebhook(json!({ "url": url.trim() }))))
        }
        "live_webhook_save" => Err("Paste the webhook URL first.".into()),
        "live_webhook_remove" => {
            live.webhook.zeroize();
            Ok(Some(Request::RemoveWebhook))
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded() -> Live {
        let mut live = Live::default();
        live.answered(&json!({"settings": {"carrier": "off"}, "status": "off", "voice_status": "off", "webhook_saved": false}), true).unwrap();
        live
    }

    #[test]
    fn every_status_has_its_own_explanation() {
        let all = ["off", "idle", "live", "needs_webhook", "needs_bot", "needs_permission", "wrong_channel", "webhook_gone", "connection_failed", "message_removed", "maybe_left"];
        let texts: std::collections::BTreeSet<_> = all.iter().map(|s| status_text(s)).collect();
        assert_eq!(texts.len(), all.len());
        assert_eq!(status_text("something new"), status_text("off"));
    }

    #[test]
    fn the_webhook_url_is_never_shown_and_is_wiped_when_sent() {
        let mut live = loaded();
        input(&mut live, "live_carrier", &json!("webhook")).unwrap();
        input(&mut live, "live_webhook", &json!("https://discord.com/api/webhooks/1/secret-part")).unwrap();
        let shown = serde_json::to_string(&sections(&Bootstrap::default(), &live, false)).unwrap();
        assert!(!shown.contains("secret-part"));
        let Some(Ok(Some(Request::SaveWebhook(body)))) = action(&mut live, "live_webhook_save") else { panic!("no request") };
        assert!(body["url"].as_str().unwrap().contains("secret-part"));
        assert!(live.webhook.is_empty());
    }

    #[test]
    fn a_live_draft_needs_a_room_and_a_name_before_saving() {
        let mut live = loaded();
        input(&mut live, "live_carrier", &json!("webhook")).unwrap();
        assert!(live.dirty());
        assert!(matches!(action(&mut live, "live_save"), Some(Err(_))));
        input(&mut live, "live_room_id", &json!("room-1")).unwrap();
        input(&mut live, "live_label", &json!("Friday games")).unwrap();
        let Some(Ok(Some(Request::Save(body)))) = action(&mut live, "live_save") else { panic!("not saved") };
        assert_eq!(body["carrier"], "webhook");
        assert_eq!(body["room_id"], "room-1");
        assert!(matches!(action(&mut live, "unrelated"), None));
        assert_eq!(input(&mut live, "public_label", &json!("x")), Ok(false));
    }

    #[test]
    fn the_bot_asks_for_message_rights_and_voice_rights_only_when_needed() {
        let mut s = Settings { carrier: "webhook".into(), voice_status_channel_id: Some("7".into()), ..Default::default() };
        assert_eq!(bot_permissions(Some(&s)), 0);
        s.carrier = "bot".into();
        assert_eq!(bot_permissions(Some(&s)), (1 << 10) | (1 << 11) | (1 << 4) | (1 << 48));
        s.voice_status_channel_id = None;
        assert_eq!(bot_permissions(Some(&s)), (1 << 10) | (1 << 11));
        assert_eq!(bot_permissions(None), 0);
    }
}
