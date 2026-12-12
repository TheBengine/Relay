//! The Chat features panel (`panel: "chat_features"`, row R50) in Server
//! settings: host link previews and fast community search, as the egui
//! toggles in `chat_features_admin_ui.rs` (same path, same administrator
//! rule, same wording). Webhooks stay in Fluxer's Webhooks tab (server admin
//! area).

use super::super::Core;
use crate::network::{AdminMethod, Command, Update};
use crate::relay_web::panel::{Action, Block, Field, PanelView, Section, Variant};
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode, Outgoing};
use relay_protocol::chat_features::{ChatFeatureSettings, ChatFeatures};
use relay_protocol::{Bootstrap, PERMISSION_ADMIN};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;

pub(super) const PANEL: &str = "chat_features";
const PATH: &str = "/api/settings/chat-features";

#[derive(Default)]
struct Chat {
    guild_id: Option<String>,
    saved: Option<ChatFeatures>,
    draft: Option<ChatFeatureSettings>,
    pending: Option<(u64, bool)>,
    error: Option<String>,
    notice: Option<String>,
}

thread_local! {
    static CHAT: RefCell<HashMap<String, Chat>> = RefCell::new(HashMap::new());
}

fn scope(bootstrap: &Bootstrap) -> String {
    format!("{}|{}", bootstrap.server_id, bootstrap.user.id)
}

fn visible(bootstrap: &Bootstrap) -> bool {
    bootstrap.capabilities.iter().any(|c| c == relay_protocol::chat_features::WEBHOOKS_CAPABILITY)
        && bootstrap.has_permission(PERMISSION_ADMIN)
}

fn view(bootstrap: &Bootstrap, state: &Chat) -> PanelView {
    let mut section = Section::new("relay-chat-features", "Chat features", Some("Extras that run on the host of this community."));
    if !visible(bootstrap) {
        section.blocks.push(Block::Note { text: "Only administrators of an up-to-date server can change chat features.".into() });
        return PanelView { sections: vec![section], ..Default::default() };
    }
    if !bootstrap.chat_features.available {
        section.blocks.push(Block::Note {
            text: "These features need an open community. In a protected community the host cannot read messages, so it cannot preview links, search them or post for other services. Your choices are kept and start working if the community becomes open.".into(),
        });
    }
    if let Some(error) = &state.error {
        section.blocks.push(Block::Error { text: error.clone() });
    }
    if let Some(notice) = &state.notice {
        section.blocks.push(Block::Success { text: notice.clone() });
    }
    let pending = state.pending.is_some();
    let (Some(saved), Some(draft)) = (&state.saved, &state.draft) else {
        if pending {
            section.blocks.push(Block::Status { text: "Loading chat features…".into(), busy: true });
        } else {
            section.actions.push(Action::new("reload", "Try again", Variant::Secondary));
        }
        return PanelView { sections: vec![section], ..Default::default() };
    };
    section.fields.push(Field::check(
        "link_previews",
        "Link Previews",
        "The host fetches the title, description and picture of links posted here, so members' PCs never contact those sites. Members can still turn previews off for themselves.",
        draft.link_previews,
    ));
    section.fields.push(Field::check(
        "community_search",
        "Fast Community Search",
        "Search uses the message index the host already keeps. No extra program runs; a search costs about as much as loading a page of messages.",
        draft.community_search,
    ));
    let dirty = *draft != saved.settings;
    if pending {
        section.blocks.push(Block::Status { text: "Saving…".into(), busy: true });
    }
    section.actions.push(Action::new("save", "Save chat features", Variant::Primary).enabled(dirty && !pending));
    PanelView { sections: vec![section], dirty, ..Default::default() }
}

fn chosen(core: &Core, community: Option<&str>) -> Result<(Bootstrap, String), ApiError> {
    let (bootstrap, url) = super::selected(core, community)
        .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
    Ok((bootstrap.clone(), url.to_owned()))
}

fn request(core: &mut Core, bootstrap: &Bootstrap, url: &str, state: &mut Chat, save: Option<ChatFeatureSettings>) -> Result<(), ApiError> {
    let origin = super::origin_of(bootstrap, url);
    let request_id = core.request_id();
    let saving = save.is_some();
    let body = save.map_or(Value::Null, |settings| serde_json::to_value(settings).unwrap_or(Value::Null));
    let method = if saving { AdminMethod::Put } else { AdminMethod::Get };
    core.on_server(&bootstrap.server_id, Command::Admin { origin, method, path: PATH.into(), body, request_id }).map_err(|refused| {
        let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.");
        ApiError::new(ErrorCode::Busy, message)
    })?;
    state.pending = Some((request_id, saving));
    state.error = None;
    state.notice = None;
    Ok(())
}

fn with_state<R>(core: &mut Core, community: Option<&str>, run: impl FnOnce(&mut Core, &Bootstrap, &str, &mut Chat) -> Result<R, ApiError>) -> Result<(R, PanelView), ApiError> {
    let (bootstrap, url) = chosen(core, community)?;
    let key = scope(&bootstrap);
    let mut state = CHAT.with(|all| all.borrow_mut().remove(&key)).unwrap_or_default();
    let result = if visible(&bootstrap) { run(core, &bootstrap, &url, &mut state) } else { Err(ApiError::field("action", "Only administrators can change chat features.")) };
    let view = view(&bootstrap, &state);
    CHAT.with(|all| all.borrow_mut().insert(key, state));
    result.map(|r| (r, view))
}

pub(super) fn get(core: &mut Core, community: Option<&str>, guild_id: Option<&str>) -> Result<PanelView, ApiError> {
    let (bootstrap, _) = chosen(core, community)?;
    if !visible(&bootstrap) {
        return Ok(view(&bootstrap, &Chat::default()));
    }
    let guild_id = guild_id.map(str::to_owned);
    with_state(core, community, |core, bootstrap, url, state| {
        state.guild_id = guild_id;
        if state.saved.is_none() && state.pending.is_none() && state.error.is_none() {
            if let Err(error) = request(core, bootstrap, url, state, None) {
                state.error = Some(error.message.clone());
            }
        }
        Ok(())
    })
    .map(|(_, view)| view)
}

pub(super) fn input(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let field = params.get("field").and_then(Value::as_str).unwrap_or_default().to_owned();
    let value = params.get("value").and_then(Value::as_bool).ok_or_else(|| ApiError::field(&field, "Expected on or off."))?;
    with_state(core, community, |_, _, _, state| {
        let draft = state.draft.as_mut().ok_or_else(|| ApiError::field("field", "Reload the page first."))?;
        match field.as_str() {
            "link_previews" => draft.link_previews = value,
            "community_search" => draft.community_search = value,
            _ => return Err(ApiError::field("field", "Unknown setting.")),
        }
        state.notice = None;
        Ok(())
    })
    .map(|(_, view)| view)
}

pub(super) fn action(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let action = params.get("action").and_then(Value::as_str).unwrap_or_default().to_owned();
    with_state(core, community, |core, bootstrap, url, state| {
        if state.pending.is_some() {
            return Err(ApiError::field("action", "Wait for the current request."));
        }
        match action.as_str() {
            "reload" => request(core, bootstrap, url, state, None),
            "discard" => {
                state.draft = state.saved.as_ref().map(|saved| saved.settings);
                Ok(())
            }
            "save" => {
                let draft = state.draft.filter(|draft| state.saved.as_ref().is_some_and(|saved| saved.settings != *draft));
                let draft = draft.ok_or_else(|| ApiError::field("action", "Nothing to save."))?;
                request(core, bootstrap, url, state, Some(draft))
            }
            _ => Err(ApiError::field("action", "Unknown button.")),
        }
    })
    .map(|(_, view)| view)
}

pub(super) fn on_update(core: &mut Core, update: &Update) {
    let (request_id, answer) = match update {
        Update::AdminResult { request_id, data } => (*request_id, Ok(data)),
        Update::RequestFailed { request_id, error } => (*request_id, Err(error.clone())),
        _ => return,
    };
    let found = CHAT.with(|all| {
        let mut all = all.borrow_mut();
        let (key, state) = all.iter_mut().find(|(_, state)| state.pending.is_some_and(|(id, _)| id == request_id))?;
        let (_, saving) = state.pending.take()?;
        match answer {
            Ok(data) => match serde_json::from_value::<ChatFeatures>(data.clone()) {
                Ok(features) => {
                    state.draft = Some(features.settings);
                    state.saved = Some(features);
                    state.notice = saving.then(|| "Chat features saved".into());
                }
                Err(_) => state.error = Some("The server returned unexpected chat settings. Reload this page.".into()),
            },
            Err(error) => state.error = Some(error),
        }
        Some((key.clone(), state.guild_id.clone()))
    });
    let Some((key, guild_id)) = found else { return };
    let server_id = key.split('|').next().unwrap_or_default().to_owned();
    let Some(bootstrap) = core.server(&server_id).cloned() else { return };
    let view = CHAT.with(|all| all.borrow().get(&key).map(|state| view(&bootstrap, state)));
    if let Some(view) = view {
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("panel", super::panels::event(PANEL, guild_id.as_deref(), &view)).to_json());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn admin() -> Bootstrap {
        let mut bootstrap = Bootstrap::default();
        bootstrap.capabilities = vec![relay_protocol::chat_features::WEBHOOKS_CAPABILITY.into(), "custom-roles-v1".into()];
        bootstrap.permissions = PERMISSION_ADMIN;
        bootstrap.chat_features.available = true;
        bootstrap
    }

    #[test]
    fn save_appears_only_after_a_change() {
        let features: ChatFeatures = serde_json::from_value(serde_json::json!({
            "available": true, "settings": {"link_previews": false, "community_search": false}
        }))
        .unwrap_or_default();
        let mut state = Chat { draft: Some(features.settings), saved: Some(features), ..Default::default() };
        let save = |state: &Chat| view(&admin(), state).sections[0].actions.iter().any(|a| a.id == "save" && a.enabled);
        assert!(!save(&state));
        state.draft.as_mut().unwrap().link_previews = !state.draft.unwrap().link_previews;
        assert!(save(&state));
    }

    #[test]
    fn members_without_admin_see_why() {
        let mut member = admin();
        member.permissions = 0;
        let v = view(&member, &Chat::default());
        assert!(v.sections[0].fields.is_empty() && v.sections[0].actions.is_empty());
    }
}
