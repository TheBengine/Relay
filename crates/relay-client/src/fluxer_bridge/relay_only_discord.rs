//! The Discord sharing panel (`panel: "discord"`, row R48) in Server settings:
//! the egui Discord page (`discord_ui.rs`) as a Rust panel. Status, the bot
//! token on the host computer, the /relay settings with Fluxer's
//! unsaved-changes bar, the public preview and the channel status message.
//! Administrators only, as in egui.
//!
//! The bot token is typed on the page and goes straight to the host's local
//! credential store through `Command::DiscordHost`; it is kept in a zeroizing
//! buffer until then and never sent back to the page.

#[path = "relay_only_discord_live.rs"]
mod live;

use super::super::Core;
use crate::network::{AdminMethod, Command, DiscordHostAction, Update};
use crate::relay_web::panel::{Action, Block, Choice, Field, PanelView, Section, Variant};
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode, Outgoing};
use relay_protocol::discord::{snowflake, DiscordBridgeSettings, DiscordBridgeView};
use relay_protocol::{Bootstrap, PERMISSION_ADMIN};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use zeroize::{Zeroize, Zeroizing};

pub(super) const PANEL: &str = "discord";
const PORTAL: &str = "https://discord.com/developers/applications";

#[derive(Clone, Copy, PartialEq)]
enum Asked {
    Load,
    Save,
    Status,
    Host,
    LiveLoad,
    LiveSave,
    LiveWebhook,
}

#[derive(Default)]
struct Discord {
    guild_id: Option<String>,
    view: Option<DiscordBridgeView>,
    draft: Option<DiscordBridgeSettings>,
    host: Option<Value>,
    host_asked: bool,
    token: Zeroizing<String>,
    message_id: String,
    pending: Vec<(u64, Asked)>,
    error: Option<String>,
    notice: Option<String>,
    /// "Live calls in Discord", on hosts with `discord-live-v1`.
    live: live::Live,
}

thread_local! {
    static DISCORD: RefCell<HashMap<String, Discord>> = RefCell::new(HashMap::new());
}

fn scope(bootstrap: &Bootstrap) -> String {
    format!("{}|{}", bootstrap.server_id, bootstrap.user.id)
}

fn has(bootstrap: &Bootstrap, capability: &str) -> bool {
    bootstrap.capabilities.iter().any(|c| c == capability)
}

fn connection_text(status: &str) -> &'static str {
    match status {
        "online" => "Connected · /relay is ready",
        "connecting" => "Connecting to Discord…",
        "needs_token" => "Setup needed · add the bot token on the host below",
        "wrong_application" => "Setup needed · the bot token belongs to a different Discord application",
        "setup_failed" => "Setup needed · check the Discord server ID and install the app there",
        "connection_failed" => "Connection failed · check the host's internet connection and bot setup",
        "session_limit" => "Discord's connection limit is reached · wait before reconnecting",
        _ => "Sharing is off",
    }
}

fn channel_status_text(status: &str) -> &'static str {
    match status {
        "online" => "One status message is active · updates when the call changes",
        "waiting_for_bot" => "Waiting for the Discord connection",
        "uncertain" => "Discord may have received the message. Relay has paused new posts to avoid duplicates. Recover it below.",
        "message_missing" => "The status message or channel is missing. Turn updates off and remove the old reference before enabling again.",
        "cleanup_needed" => "The old status may still be visible. Restore the original bot's access and remove it below.",
        "binding_changed" => "The old status belongs to a different host, app or bot. It is kept untouched; use its original host to remove it.",
        "needs_permission" => "Check the bot's View Channel, Send Messages and Read Message History permissions.",
        "wrong_channel" => "Choose a text channel in the configured Discord server.",
        "connection_failed" => "Discord did not answer · Relay will retry with a longer delay",
        "metadata_failed" => "Relay could not read the saved status information. Contact the host.",
        _ => "Automatic channel updates are off",
    }
}

/// Bot-only installation, from parsed ids only (egui's `discord_install_url`).
fn install_url(settings: &DiscordBridgeSettings, supports_status: bool, live: Option<&live::Settings>) -> Option<String> {
    let app = snowflake(&settings.application_id)?;
    let guild = snowflake(&settings.guild_id)?;
    let permissions = if supports_status && settings.status_enabled { (1_u64 << 10) | (1_u64 << 11) | (1_u64 << 16) } else { 0 };
    let permissions = permissions | live::bot_permissions(live);
    let mut link = url::Url::parse("https://discord.com/oauth2/authorize").ok()?;
    link.query_pairs_mut()
        .append_pair("client_id", &app.to_string())
        .append_pair("guild_id", &guild.to_string())
        .append_pair("disable_guild_select", "true")
        .append_pair("integration_type", "0")
        .append_pair("scope", "bot applications.commands")
        .append_pair("permissions", &permissions.to_string());
    Some(link.into())
}

fn setup_problem(settings: &DiscordBridgeSettings) -> Option<&'static str> {
    if settings.valid() {
        return None;
    }
    if settings.enabled {
        if snowflake(&settings.application_id).is_none() {
            return Some("Enter the Discord Application ID: digits only, with no spaces. Copy it from your app's General Information page.");
        }
        if snowflake(&settings.guild_id).is_none() {
            return Some("Enter the Discord Server ID: digits only, with no spaces. Enable Developer Mode, then right-click your Discord server and choose Copy Server ID.");
        }
        if settings.channel_id.as_ref().is_none_or(|id| id.is_empty()) {
            return Some("Choose the public Relay voice room you want to share.");
        }
        if settings.public_label.trim().is_empty() {
            return Some("Add a public label so your friends can recognise the call.");
        }
        if settings.join_instructions.trim().is_empty() {
            return Some("Add instructions explaining how your friends can join Relay.");
        }
        if settings.status_enabled && settings.status_channel_id.as_deref().and_then(snowflake).is_none() {
            return Some("For channel updates, enter a Discord text Channel ID. Enable Developer Mode, then right-click the text channel and choose Copy Channel ID.");
        }
    }
    Some("Check the field lengths and remove unsupported control characters before saving.")
}

fn policy_body(settings: &DiscordBridgeSettings, supports_status: bool) -> Value {
    let mut body = json!(settings);
    if !supports_status {
        if let Some(fields) = body.as_object_mut() {
            fields.remove("status_enabled");
            fields.remove("status_channel_id");
        }
    }
    body
}

fn text(id: &str, label: &str, value: &str, placeholder: &str, max: u32) -> Field {
    Field::Text { id: id.into(), label: label.into(), value: value.into(), placeholder: Some(placeholder.into()), max: Some(max), error: None }
}

fn busy_with(state: &Discord, asked: &[Asked]) -> bool {
    state.pending.iter().any(|(_, a)| asked.contains(a))
}

fn view(bootstrap: &Bootstrap, local: bool, state: &Discord) -> PanelView {
    let mut top = Section::new("relay-discord", "Discord", Some("Let friends use /relay in your Discord server to see the shared call and how to join."));
    if !bootstrap.has_permission(PERMISSION_ADMIN) {
        top.blocks.push(Block::Note { text: "Only administrators can set up Discord sharing.".into() });
        return PanelView { sections: vec![top], ..Default::default() };
    }
    if !has(bootstrap, "discord-command-v1") {
        top.blocks.push(Block::Note { text: "Update the community host to configure Discord sharing.".into() });
        return PanelView { sections: vec![top], ..Default::default() };
    }
    let supports_status = has(bootstrap, "discord-channel-status-v1");
    top.blocks.push(Block::Text {
        text: "Off by default. Only the public label, participant count and instructions below are shared. Names, messages and encryption keys are kept private.".into(),
    });
    top.blocks.push(Block::Note { text: "Sharing runs on the community host while the server is running. Turn it off here to stop it.".into() });
    if let Some(error) = &state.error {
        top.blocks.push(Block::Error { text: error.clone() });
    }
    if let Some(notice) = &state.notice {
        top.blocks.push(Block::Success { text: notice.clone() });
    }
    let loading = busy_with(state, &[Asked::Load, Asked::Save, Asked::Status]);
    match &state.view {
        Some(view) if view.connection == "online" => top.blocks.push(Block::Success { text: connection_text("online").into() }),
        Some(view) => top.blocks.push(Block::Status { text: connection_text(&view.connection).into(), busy: view.connection == "connecting" }),
        None if loading => top.blocks.push(Block::Status { text: "Loading Discord settings…".into(), busy: true }),
        None => {}
    }
    top.actions.push(Action::new("refresh", "Refresh status & preview", Variant::Secondary).enabled(!loading));
    let mut sections = vec![top];

    // The bot token, on the host computer only.
    let mut host = Section::new("relay-discord-token", "Bot token · host computer only", None);
    if !has(bootstrap, "discord-host-credentials-v1") {
        host.blocks.push(Block::Note { text: "Update the community host to save the bot token through Relay.".into() });
    } else if !local {
        host.blocks.push(Block::Note {
            text: "Open Relay on the computer hosting this community and connect to its local address to configure the token.".into(),
        });
    } else {
        let host_busy = busy_with(state, &[Asked::Host]);
        let status = state.host.as_ref();
        let ready = status.is_some_and(|s| s["supported"] == true);
        let line = match status {
            Some(s) if s["failed"] == true => "Windows could not read this host's credential. Refresh or paste a replacement.",
            Some(s) => match s["source"].as_str() {
                Some("saved") => "Token saved on this Windows host",
                Some("environment") => "Token supplied by the host's environment",
                Some("removed") => "Token removed · old environment credentials remain disabled",
                _ => "No bot token saved",
            },
            None => "Checking local host access…",
        };
        host.blocks.push(Block::Status { text: line.into(), busy: status.is_none() && host_busy });
        host.blocks.push(Block::Note {
            text: "Paste your Discord bot token here. Windows protects it on this host; it is kept out of Relay backups and other clients. Saving does not enable sharing.".into(),
        });
        host.fields.push(Field::Password { id: "token".into(), label: "Bot token".into(), value: String::new(), placeholder: Some("Paste bot token".into()), max: Some(512), error: None });
        let usable = ready && !host_busy;
        host.actions.push(Action::new("save_token", "Save token", Variant::Primary).enabled(usable && !state.token.trim().is_empty()));
        host.actions.push(
            Action::new("remove_token", "Remove token", Variant::Secondary)
                .enabled(usable)
                .confirm("Remove the bot token?", "/relay stops working until a token is saved again.", "Remove", None),
        );
        host.actions.push(Action::new("reconnect", "Reconnect Discord", Variant::Secondary).enabled(usable));
        host.actions.push(Action::new("refresh_host", "Refresh host access", Variant::Secondary).enabled(!host_busy));
    }
    sections.push(host);

    let (Some(view), Some(draft)) = (&state.view, &state.draft) else {
        return PanelView { sections, ..Default::default() };
    };
    let saving = busy_with(state, &[Asked::Save]);

    // /relay settings.
    let mut settings = Section::new("relay-discord-settings", "/relay in Discord", None);
    settings.fields.push(Field::Check { id: "enabled".into(), label: "Enable /relay in Discord".into(), description: None, value: draft.enabled });
    let mut rooms = vec![Choice { value: String::new(), label: "None".into(), description: None, disabled: false }];
    rooms.extend(
        bootstrap
            .channels
            .iter()
            .filter(|c| c.kind == "voice" && c.visibility == "public" && c.voice_parent_id.is_none() && !bootstrap.conversations.iter().any(|t| t.channel_id == c.id))
            .map(|c| Choice { value: c.id.clone(), label: c.name.clone(), description: None, disabled: false }),
    );
    settings.fields.push(Field::Select { id: "channel_id".into(), label: "Shared voice room".into(), value: draft.channel_id.clone().unwrap_or_default(), options: rooms });
    settings.fields.push(text("public_label", "Public label", &draft.public_label, "e.g. Let's play", 80));
    settings.fields.push(text("join_instructions", "How friends join", &draft.join_instructions, "Open Relay, connect to … and ask … for an invitation.", 700));
    settings.fields.push(text("application_id", "Discord application ID", &draft.application_id, "Application ID from the Discord Developer Portal", 20));
    settings.fields.push(text("discord_server_id", "Discord server ID", &draft.guild_id, "The Discord server where /relay will be available", 20));
    settings.blocks.push(Block::Note {
        text: "Choose a public community room without special channel permissions. Write join instructions you are happy to share in Discord: no invitation, server address or key is added automatically.".into(),
    });
    settings.blocks.push(Block::Note {
        text: "Create a Discord app, allow installation to a server, then copy its Application ID from General Information. Save its bot token on the host above. For the Server ID, enable Developer Mode in Discord, right-click your Discord server and choose Copy Server ID.".into(),
    });
    settings.blocks.push(Block::Link { text: "Create or open your Discord app".into(), url: PORTAL.into() });
    if supports_status {
        settings.fields.push(Field::Check {
            id: "status_enabled".into(),
            label: "Keep one call status message in a Discord channel".into(),
            description: Some("Off by default. Posts the public preview once, then edits it only when the call changes, at most once every 15 seconds. No names, private rooms, automatic invitations or pings.".into()),
            value: draft.status_enabled,
        });
        settings.fields.push(text("status_channel_id", "Discord text channel ID", draft.status_channel_id.as_deref().unwrap_or_default(), "Right-click the text channel in Developer Mode → Copy Channel ID", 20));
    } else {
        settings.blocks.push(Block::Note { text: "Update the community host to enable automatic channel updates.".into() });
    }
    let live_draft = state.live.draft.as_ref().filter(|_| has(bootstrap, live::CAPABILITY));
    match install_url(draft, supports_status, live_draft) {
        Some(link) => {
            settings.blocks.push(Block::Link { text: "Install app in this Discord server".into(), url: link });
            settings.blocks.push(Block::Note {
                text: if live::bot_permissions(live_draft) != 0 {
                    "This also requests the rights the live message needs (View Channel and Send Messages, and Manage Channels for the voice channel status). Allow them in the chosen channels too."
                } else if supports_status && draft.status_enabled {
                    "This requests View Channel, Send Messages and Read Message History. Allow these in the chosen text channel too."
                } else {
                    "This installs /relay without requesting channel-message permissions. If you enable channel updates later, use this link again to grant their permissions."
                }
                .into(),
            });
        }
        None => settings.blocks.push(Block::Note { text: "Enter a valid Application ID and Server ID to get the installation link.".into() }),
    }
    let settings_dirty = *draft != view.settings;
    let dirty = settings_dirty || state.live.dirty();
    if settings_dirty {
        if let Some(problem) = setup_problem(draft) {
            settings.blocks.push(Block::Warning { title: "Before saving".into(), text: problem.into() });
        }
    }
    settings.actions.push(Action::new("save", "Save changes", Variant::Primary).enabled(settings_dirty && draft.valid() && !saving));
    sections.push(settings);

    // What Discord sees.
    let mut preview = Section::new("relay-discord-preview", "Current public preview", Some("The /relay command replies only to the person who uses it."));
    match &view.public_preview {
        Some(content) => preview.blocks.push(Block::Code { text: content.clone(), copy: None }),
        None => preview.blocks.push(Block::Note { text: "Nothing is shared. Enable a valid public room to see its current preview.".into() }),
    }
    sections.push(preview);

    if supports_status {
        let status_busy = busy_with(state, &[Asked::Status, Asked::Save]);
        let value = if view.channel_status.is_empty() { "off" } else { view.channel_status.as_str() };
        let mut channel = Section::new(
            "relay-discord-status",
            "Discord channel updates",
            Some("Removal needs the original bot's access. If Discord is unavailable or creation was uncertain, Relay keeps a warning rather than claiming the message was removed."),
        );
        channel.blocks.push(Block::Text { text: channel_status_text(value).into() });
        if value == "uncertain" {
            channel.blocks.push(Block::Note {
                text: "In Discord, enable Developer Mode and right-click this bot's status message → Copy Message ID. Relay checks the author and original creation nonce; it never searches other messages.".into(),
            });
            channel.fields.push(text("message_id", "Discord message ID", &state.message_id, "Discord message ID", 20));
            channel.actions.push(Action::new("recover", "Recover this status message", Variant::Secondary).enabled(!status_busy && snowflake(&state.message_id).is_some()));
        }
        channel.actions.push(
            Action::new("cleanup", "Turn off channel updates & remove status", Variant::Secondary)
                .enabled(!status_busy)
                .confirm("Turn off channel updates?", "Relay removes its status message from the Discord channel.", "Turn off", None),
        );
        sections.push(channel);
    }
    if has(bootstrap, live::CAPABILITY) {
        sections.extend(live::sections(bootstrap, &state.live, busy_with(state, &[Asked::LiveLoad, Asked::LiveSave, Asked::LiveWebhook])));
    }
    PanelView { sections, dirty, ..Default::default() }
}

fn chosen(core: &Core, community: Option<&str>) -> Result<(Bootstrap, String), ApiError> {
    let (bootstrap, url) = super::selected(core, community)
        .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
    Ok((bootstrap.clone(), url.to_owned()))
}

fn send(core: &mut Core, bootstrap: &Bootstrap, state: &mut Discord, command: Command, request_id: u64, asked: Asked) -> Result<(), ApiError> {
    core.on_server(&bootstrap.server_id, command).map_err(|refused| {
        let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.");
        ApiError::new(ErrorCode::Busy, message)
    })?;
    state.pending.push((request_id, asked));
    state.error = None;
    state.notice = None;
    Ok(())
}

fn admin(core: &mut Core, bootstrap: &Bootstrap, url: &str, state: &mut Discord, asked: Asked, method: AdminMethod, path: &str, body: Value) -> Result<(), ApiError> {
    let origin = super::origin_of(bootstrap, url);
    let request_id = core.request_id();
    send(core, bootstrap, state, Command::Admin { origin, method, path: path.into(), body, request_id }, request_id, asked)
}

fn host(core: &mut Core, bootstrap: &Bootstrap, url: &str, state: &mut Discord, action: DiscordHostAction) -> Result<(), ApiError> {
    let origin = super::origin_of(bootstrap, url);
    let request_id = core.request_id();
    state.host_asked = true;
    send(core, bootstrap, state, Command::DiscordHost { origin, action, request_id }, request_id, Asked::Host)
}

fn local_token_page(bootstrap: &Bootstrap, url: &str) -> bool {
    bootstrap.has_permission(PERMISSION_ADMIN) && has(bootstrap, "discord-host-credentials-v1") && crate::local_host::is_local_url(url)
}

fn with_state(
    core: &mut Core,
    community: Option<&str>,
    run: impl FnOnce(&mut Core, &Bootstrap, &str, &mut Discord) -> Result<(), ApiError>,
) -> Result<PanelView, ApiError> {
    let (bootstrap, url) = chosen(core, community)?;
    let local = crate::local_host::is_local_url(&url);
    if !bootstrap.has_permission(PERMISSION_ADMIN) || !has(&bootstrap, "discord-command-v1") {
        return Ok(view(&bootstrap, local, &Discord::default()));
    }
    let key = scope(&bootstrap);
    let mut state = DISCORD.with(|all| all.borrow_mut().remove(&key)).unwrap_or_default();
    let result = run(core, &bootstrap, &url, &mut state);
    if !local_token_page(&bootstrap, &url) {
        state.token.zeroize();
    }
    let view = view(&bootstrap, local, &state);
    DISCORD.with(|all| all.borrow_mut().insert(key, state));
    result.map(|()| view)
}

pub(super) fn get(core: &mut Core, community: Option<&str>, guild_id: Option<&str>) -> Result<PanelView, ApiError> {
    let guild_id = guild_id.map(str::to_owned);
    with_state(core, community, |core, bootstrap, url, state| {
        state.guild_id = guild_id;
        if state.view.is_none() && !busy_with(state, &[Asked::Load]) && state.error.is_none() {
            admin(core, bootstrap, url, state, Asked::Load, AdminMethod::Get, "/api/discord", Value::Null)?;
        }
        if has(bootstrap, live::CAPABILITY) && state.live.view.is_none() && !busy_with(state, &[Asked::LiveLoad]) && state.error.is_none() {
            admin(core, bootstrap, url, state, Asked::LiveLoad, AdminMethod::Get, live::PATH, Value::Null)?;
        }
        if local_token_page(bootstrap, url) && !state.host_asked {
            host(core, bootstrap, url, state, DiscordHostAction::Status)?;
        }
        Ok(())
    })
}

pub(super) fn input(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let field = params.get("field").and_then(Value::as_str).unwrap_or_default().to_owned();
    let value = params.get("value").cloned().unwrap_or(Value::Null);
    with_state(core, community, |_, bootstrap, _, state| {
        let text = value.as_str().unwrap_or_default();
        match field.as_str() {
            "token" => {
                state.token.zeroize();
                state.token.push_str(text);
                return Ok(());
            }
            "message_id" => {
                state.message_id = text.chars().filter(char::is_ascii_digit).take(20).collect();
                return Ok(());
            }
            _ => {}
        }
        if has(bootstrap, live::CAPABILITY) && live::input(&mut state.live, &field, &value).map_err(|error| ApiError::field(&field, error))? {
            return Ok(());
        }
        let draft = state.draft.as_mut().ok_or_else(|| ApiError::field(&field, "The Discord settings are not loaded."))?;
        let on = value.as_bool().unwrap_or(false);
        let limited = |max: usize| text.chars().take(max).collect::<String>();
        match field.as_str() {
            "enabled" => draft.enabled = on,
            "status_enabled" => draft.status_enabled = on,
            "channel_id" => draft.channel_id = (!text.is_empty()).then(|| text.to_owned()),
            "public_label" => draft.public_label = limited(80),
            "join_instructions" => draft.join_instructions = limited(700),
            "application_id" => draft.application_id = limited(20),
            "discord_server_id" => draft.guild_id = limited(20),
            "status_channel_id" => {
                let channel = limited(20);
                draft.status_channel_id = (!channel.trim().is_empty()).then(|| channel.trim().to_owned());
            }
            _ => return Err(ApiError::field("field", "Unknown setting.")),
        }
        Ok(())
    })
}

pub(super) fn action(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let action = params.get("action").and_then(Value::as_str).unwrap_or_default().to_owned();
    with_state(core, community, |core, bootstrap, url, state| {
        let supports_status = has(bootstrap, "discord-channel-status-v1");
        if has(bootstrap, live::CAPABILITY) {
            if busy_with(state, &[Asked::LiveSave, Asked::LiveWebhook]) && action.starts_with("live_") {
                return Err(ApiError::field("action", "Wait for the current step."));
            }
            if let Some(chosen) = live::action(&mut state.live, &action) {
                let (asked, method, path, body) = match chosen.map_err(|error| ApiError::field("action", error))? {
                    None => return Ok(()),
                    Some(live::Request::Save(body)) => (Asked::LiveSave, AdminMethod::Patch, live::PATH, body),
                    Some(live::Request::SaveWebhook(body)) => (Asked::LiveWebhook, AdminMethod::Put, live::WEBHOOK_PATH, body),
                    Some(live::Request::RemoveWebhook) => (Asked::LiveWebhook, AdminMethod::Delete, live::WEBHOOK_PATH, Value::Null),
                };
                return admin(core, bootstrap, url, state, asked, method, path, body);
            }
        }
        match action.as_str() {
            "refresh" if !busy_with(state, &[Asked::Load]) => {
                if has(bootstrap, live::CAPABILITY) && !busy_with(state, &[Asked::LiveLoad, Asked::LiveSave, Asked::LiveWebhook]) {
                    admin(core, bootstrap, url, state, Asked::LiveLoad, AdminMethod::Get, live::PATH, Value::Null)?;
                }
                admin(core, bootstrap, url, state, Asked::Load, AdminMethod::Get, "/api/discord", Value::Null)
            }
            "discard" => {
                state.draft = state.view.as_ref().map(|view| view.settings.clone());
                state.live.draft = state.live.view.as_ref().map(|view| view.settings.clone());
                Ok(())
            }
            // The unsaved-changes bar: the live settings are saved with it.
            "save" if state.draft.as_ref().zip(state.view.as_ref()).is_none_or(|(d, v)| *d == v.settings) && state.live.dirty() => {
                let Some(Ok(Some(live::Request::Save(body)))) = live::action(&mut state.live, "live_save") else {
                    return Err(ApiError::field("action", state.live.draft.as_ref().and_then(live::problem).unwrap_or("Check the live settings.")));
                };
                admin(core, bootstrap, url, state, Asked::LiveSave, AdminMethod::Patch, live::PATH, body)
            }
            "save" => {
                let draft = state.draft.clone().ok_or_else(|| ApiError::field("action", "The Discord settings are not loaded."))?;
                if !draft.valid() {
                    return Err(ApiError::field("action", setup_problem(&draft).unwrap_or("Check the settings.")));
                }
                admin(core, bootstrap, url, state, Asked::Save, AdminMethod::Patch, "/api/discord", policy_body(&draft, supports_status))?;
                if has(bootstrap, live::CAPABILITY) && state.live.dirty() {
                    if let Some(Ok(Some(live::Request::Save(body)))) = live::action(&mut state.live, "live_save") {
                        admin(core, bootstrap, url, state, Asked::LiveSave, AdminMethod::Patch, live::PATH, body)?;
                    }
                }
                Ok(())
            }
            "recover" if snowflake(&state.message_id).is_some() => {
                let body = json!({"message_id": state.message_id});
                admin(core, bootstrap, url, state, Asked::Status, AdminMethod::Post, "/api/discord/status/recover", body)
            }
            "cleanup" => admin(core, bootstrap, url, state, Asked::Status, AdminMethod::Post, "/api/discord/status/cleanup", Value::Null),
            "save_token" | "remove_token" | "reconnect" | "refresh_host" if local_token_page(bootstrap, url) => {
                if busy_with(state, &[Asked::Host]) {
                    return Err(ApiError::field("action", "Wait for the current step."));
                }
                let chosen = match action.as_str() {
                    "save_token" if !state.token.trim().is_empty() => DiscordHostAction::Save(std::mem::take(&mut state.token)),
                    "save_token" => return Err(ApiError::field("token", "Paste the bot token first.")),
                    "remove_token" => {
                        state.token.zeroize();
                        DiscordHostAction::Remove
                    }
                    "reconnect" => DiscordHostAction::Retry,
                    _ => DiscordHostAction::Status,
                };
                host(core, bootstrap, url, state, chosen)
            }
            _ => Err(ApiError::field("action", "This button is not available now.")),
        }
    })
}

fn redraw(core: &mut Core, key: &str) {
    let server_id = key.split('|').next().unwrap_or_default().to_owned();
    let Some(bootstrap) = core.server(&server_id).cloned() else { return };
    let local = core.server_url(&server_id).is_some_and(crate::local_host::is_local_url);
    let found = DISCORD.with(|all| all.borrow().get(key).map(|state| (view(&bootstrap, local, state), state.guild_id.clone())));
    if let Some((view, guild_id)) = found {
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("panel", super::panels::event(PANEL, guild_id.as_deref(), &view)).to_json());
    }
}

pub(super) fn on_update(core: &mut Core, update: &Update) {
    let (request_id, answer) = match update {
        Update::AdminResult { request_id, data } => (*request_id, Ok(data)),
        Update::RequestFailed { request_id, error } => (*request_id, Err(error)),
        _ => return,
    };
    let found = DISCORD.with(|all| {
        let mut all = all.borrow_mut();
        let (key, state) = all.iter_mut().find(|(_, state)| state.pending.iter().any(|(id, _)| *id == request_id))?;
        let index = state.pending.iter().position(|(id, _)| *id == request_id)?;
        let (_, asked) = state.pending.remove(index);
        let mut reload = false;
        let mut reload_live = false;
        match answer {
            Err(error) => state.error = Some(error.clone()),
            Ok(data) if matches!(asked, Asked::LiveLoad | Asked::LiveSave | Asked::LiveWebhook) => {
                // A save replaces the draft; a load or a webhook change keeps
                // unsaved changes.
                // The host's announcer picks a change up a moment later: read
                // its status once more.
                reload_live = asked != Asked::LiveLoad;
                match state.live.answered(data, asked == Asked::LiveSave) {
                    Ok(()) if asked == Asked::LiveSave => state.notice = Some("Live call settings saved.".into()),
                    Ok(()) if asked == Asked::LiveWebhook => {
                        let saved = state.live.view.as_ref().is_some_and(|view| view.webhook_saved);
                        state.notice = Some(if saved { "Webhook URL saved on the host." } else { "Webhook URL removed." }.into());
                    }
                    Ok(()) => {}
                    Err(error) => state.error = Some(error),
                }
            }
            Ok(data) if asked == Asked::Host => {
                state.host = Some(data.clone());
                // A token change can change the connection: read it again.
                reload = true;
            }
            Ok(data) => match serde_json::from_value::<DiscordBridgeView>(data.clone()) {
                Ok(view) => {
                    // A save, or a first load, replaces the draft; a refresh keeps
                    // unsaved changes.
                    if asked != Asked::Load || state.draft.is_none() {
                        state.draft = Some(view.settings.clone());
                    }
                    if asked == Asked::Save {
                        state.notice = Some("Discord settings saved.".into());
                    }
                    state.view = Some(view);
                }
                Err(_) => state.error = Some("The server's answer could not be read.".into()),
            },
        }
        let reload = reload && !state.pending.iter().any(|(_, a)| *a == Asked::Load);
        let reload_live = reload_live && !state.pending.iter().any(|(_, a)| matches!(a, Asked::LiveLoad | Asked::LiveSave | Asked::LiveWebhook));
        Some((key.clone(), reload, reload_live))
    });
    let Some((key, reload, reload_live)) = found else { return };
    if reload_live {
        let server_id = key.split('|').next().unwrap_or_default().to_owned();
        if let (Some(bootstrap), Some(url)) = (core.server(&server_id).cloned(), core.server_url(&server_id).map(str::to_owned)) {
            let mut state = DISCORD.with(|all| all.borrow_mut().remove(&key)).unwrap_or_default();
            // `admin` clears the notice; the save's notice stays.
            let notice = state.notice.take();
            if let Err(error) = admin(core, &bootstrap, &url, &mut state, Asked::LiveLoad, AdminMethod::Get, live::PATH, Value::Null) {
                state.error = Some(error.message.clone());
            }
            state.notice = notice;
            DISCORD.with(|all| all.borrow_mut().insert(key.clone(), state));
        }
    }
    if reload {
        let server_id = key.split('|').next().unwrap_or_default().to_owned();
        if let (Some(bootstrap), Some(url)) = (core.server(&server_id).cloned(), core.server_url(&server_id).map(str::to_owned)) {
            let mut state = DISCORD.with(|all| all.borrow_mut().remove(&key)).unwrap_or_default();
            if let Err(error) = admin(core, &bootstrap, &url, &mut state, Asked::Load, AdminMethod::Get, "/api/discord", Value::Null) {
                state.error = Some(error.message.clone());
            }
            DISCORD.with(|all| all.borrow_mut().insert(key.clone(), state));
        }
    }
    redraw(core, &key);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn admin_bootstrap(capabilities: &[&str]) -> Bootstrap {
        let mut bootstrap = Bootstrap::default();
        bootstrap.user.role = "admin".into();
        bootstrap.capabilities = capabilities.iter().map(|c| (*c).to_owned()).collect();
        bootstrap
    }

    fn loaded() -> Discord {
        let view = DiscordBridgeView {
            settings: DiscordBridgeSettings::default(),
            connection: "off".into(),
            channel_status: String::new(),
            public_preview: None,
        };
        Discord { draft: Some(view.settings.clone()), view: Some(view), ..Default::default() }
    }

    #[test]
    fn the_token_is_never_sent_back_and_only_the_host_can_set_it() {
        let mut state = loaded();
        state.token = Zeroizing::new("secret-token".into());
        state.host = Some(json!({"source": "none", "supported": true, "failed": false}));
        let caps = ["discord-command-v1", "discord-host-credentials-v1"];
        let here = view(&admin_bootstrap(&caps), true, &state);
        let json = serde_json::to_string(&here).unwrap();
        assert!(!json.contains("secret-token"));
        let token = here.sections.iter().find(|s| s.id == "relay-discord-token").unwrap();
        assert!(token.actions.iter().any(|a| a.id == "save_token" && a.enabled));
        let elsewhere = view(&admin_bootstrap(&caps), false, &state);
        let token = elsewhere.sections.iter().find(|s| s.id == "relay-discord-token").unwrap();
        assert!(token.fields.is_empty() && token.actions.is_empty());
    }

    #[test]
    fn an_enabled_draft_without_ids_cannot_be_saved_and_says_why() {
        let mut state = loaded();
        state.draft.as_mut().unwrap().enabled = true;
        let shown = view(&admin_bootstrap(&["discord-command-v1"]), false, &state);
        assert!(shown.dirty);
        let settings = shown.sections.iter().find(|s| s.id == "relay-discord-settings").unwrap();
        assert!(settings.actions.iter().any(|a| a.id == "save" && !a.enabled));
        assert!(settings.blocks.iter().any(|b| matches!(b, Block::Warning { text, .. } if text.contains("Application ID"))));
    }

    #[test]
    fn the_install_link_has_only_parsed_ids_and_minimal_permissions() {
        let settings = DiscordBridgeSettings { application_id: "123".into(), guild_id: "456".into(), ..Default::default() };
        let link = install_url(&settings, true, None).unwrap();
        assert!(link.contains("client_id=123") && link.contains("guild_id=456") && link.contains("permissions=0"));
        let bad = DiscordBridgeSettings { application_id: "12a".into(), guild_id: "456".into(), ..Default::default() };
        assert!(install_url(&bad, true, None).is_none());
        let live = live::Settings { carrier: "bot".into(), ..Default::default() };
        assert!(install_url(&settings, true, Some(&live)).unwrap().contains(&format!("permissions={}", (1_u64 << 10) | (1 << 11))));
    }

    #[test]
    fn members_and_old_hosts_see_only_why() {
        assert_eq!(view(&Bootstrap::default(), false, &loaded()).sections.len(), 1);
        assert_eq!(view(&admin_bootstrap(&[]), false, &loaded()).sections.len(), 1);
    }
}
