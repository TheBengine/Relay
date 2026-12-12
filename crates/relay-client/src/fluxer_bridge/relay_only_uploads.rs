//! The File limits panel (`panel: "uploads"`, row R49) in Server settings:
//! the owner's upload policy, as the egui editor in `upload_settings_ui.rs`
//! (same path, same owner rule, same revision check on save, same wording).
//! Keep the two in step.

use super::super::Core;
use crate::network::{AdminMethod, Command, Update};
use crate::relay_web::panel::{Action, Block, Choice, Field, PanelView, Section, Variant};
use relay_fluxer_bridge::relay_host::{ApiError, Outgoing};
use relay_protocol::{Bootstrap, UploadPolicy};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;

pub(super) const PANEL: &str = "uploads";
const PATH: &str = "/api/settings/uploads";
const MIB: u64 = 1024 * 1024;

#[derive(Default)]
struct Uploads {
    /// The page's guild id, for the redraw event.
    guild_id: Option<String>,
    baseline: Option<UploadPolicy>,
    draft: Option<UploadPolicy>,
    submitted: Option<UploadPolicy>,
    /// The request in flight and whether it saves.
    pending: Option<(u64, bool)>,
    error: Option<String>,
    saved: bool,
}

thread_local! {
    /// Per "server id|user id": a draft never moves to another login.
    static UPLOADS: RefCell<HashMap<String, Uploads>> = RefCell::new(HashMap::new());
}

fn owner(bootstrap: &Bootstrap) -> bool {
    bootstrap.user.role == "admin"
}

fn same_fields(a: &UploadPolicy, b: &UploadPolicy) -> bool {
    a.default_file_bytes == b.default_file_bytes && a.max_file_bytes == b.max_file_bytes && a.role_limits == b.role_limits
}

fn label(bytes: u64) -> String {
    if bytes == 0 {
        "Disabled".into()
    } else if bytes.is_multiple_of(MIB) {
        format!("{} MiB", bytes / MIB)
    } else {
        format!("{:.2} MiB ({bytes} bytes)", bytes as f64 / MIB as f64)
    }
}

/// As `decode_upload_policy_reply` in the egui editor.
fn decode(data: &Value, submitted: Option<&UploadPolicy>) -> Result<UploadPolicy, String> {
    if !["revision", "default_file_bytes", "max_file_bytes", "role_limits"].iter().all(|field| data.get(*field).is_some()) {
        return Err("The server returned incomplete upload limits. Reload before saving.".into());
    }
    let policy: UploadPolicy =
        serde_json::from_value(data.clone()).map_err(|_| "The server returned invalid upload limits. Reload before saving.")?;
    if !policy.valid() {
        return Err("The server returned invalid upload limits. Reload before saving.".into());
    }
    if submitted.is_some_and(|sent| sent.revision.checked_add(1) != Some(policy.revision) || !same_fields(sent, &policy)) {
        return Err("The upload settings changed unexpectedly. Your draft is kept; reload before saving.".into());
    }
    Ok(policy)
}

fn scope(bootstrap: &Bootstrap) -> String {
    format!("{}|{}", bootstrap.server_id, bootstrap.user.id)
}

fn request(core: &mut Core, server_id: &str, url: &str, state: &mut Uploads, save: Option<UploadPolicy>) -> Result<(), ApiError> {
    let bootstrap = core.server(server_id).ok_or_else(|| ApiError::not_available("Relay is not signed in there."))?;
    let origin = super::origin_of(bootstrap, url);
    let request_id = core.request_id();
    let saving = save.is_some();
    let body = save.as_ref().map_or(Value::Null, |policy| serde_json::to_value(policy).unwrap_or(Value::Null));
    let method = if saving { AdminMethod::Put } else { AdminMethod::Get };
    core.on_server(server_id, Command::Admin { origin, method, path: PATH.into(), body, request_id }).map_err(|refused| {
        let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.");
        ApiError::new(relay_fluxer_bridge::relay_host::ErrorCode::Busy, message)
    })?;
    state.pending = Some((request_id, saving));
    state.submitted = save;
    state.error = None;
    state.saved = false;
    Ok(())
}

fn limit_options(extra: Option<u64>, inherit: bool) -> Vec<Choice> {
    let mut options = Vec::new();
    if inherit {
        options.push(Choice { value: "default".into(), label: "Use default".into(), description: None, disabled: false });
    }
    let mut values: Vec<u64> = (0..=25).map(|mib| mib * MIB).collect();
    if let Some(extra) = extra.filter(|bytes| !values.contains(bytes)) {
        values.push(extra);
        values.sort_unstable();
    }
    options.extend(values.into_iter().map(|bytes| Choice { value: bytes.to_string(), label: label(bytes), description: None, disabled: false }));
    options
}

fn select(id: &str, label_text: &str, value: String, options: Vec<Choice>) -> Field {
    Field::Select { id: id.into(), label: label_text.into(), value, options }
}

fn view(bootstrap: &Bootstrap, state: &Uploads) -> PanelView {
    let mut section = Section::new("relay-uploads", "Uploads", Some("File allowances for this community."));
    section.blocks.push(Block::Text {
        text: "Choose the default and role allowances for files. Only server administrators can edit this policy.".into(),
    });
    section.blocks.push(Block::Note {
        text: "Limits cover the whole transferred file, including encryption overhead. Relay supports at most 25 MiB per file and 50 MiB of pending files.".into(),
    });
    if let Some(error) = &state.error {
        section.blocks.push(Block::Error { text: error.clone() });
    }
    if let Some((_, saving)) = state.pending {
        section.blocks.push(Block::Status {
            text: if saving { "Saving upload limits…" } else { "Loading upload limits…" }.into(),
            busy: true,
        });
    }
    let pending = state.pending.is_some();
    let mut dirty = false;
    match &state.draft {
        Some(draft) => {
            section.fields.push(select("max_file_bytes", "Maximum file size", draft.max_file_bytes.to_string(), limit_options(Some(draft.max_file_bytes), false)));
            section.fields.push(select("default_file_bytes", "Default member limit", draft.default_file_bytes.to_string(), limit_options(Some(draft.default_file_bytes), false)));
            if draft.default_file_bytes > draft.max_file_bytes {
                section.blocks.push(Block::Error { text: "The default must not exceed the server maximum.".into() });
            }
            section.blocks.push(Block::Note {
                text: "Role entries inherit the default unless set explicitly. The largest explicit allowance among a member's roles wins, capped by the server maximum. Disabled means zero only when no other explicit role grants more. Server administrators use the maximum.".into(),
            });
            for role in &bootstrap.roles {
                let current = draft.role_limits.get(&role.id).copied();
                section.fields.push(select(
                    &format!("role:{}", role.id),
                    &role.name,
                    current.map_or_else(|| "default".into(), |bytes| bytes.to_string()),
                    limit_options(current, true),
                ));
            }
            if draft.role_limits.keys().any(|id| !bootstrap.roles.iter().any(|role| &role.id == id)) {
                section.blocks.push(Block::Note { text: "An unavailable role still has an override.".into() });
                section.actions.push(Action::new("remove_unavailable", "Remove override", Variant::Secondary).enabled(!pending));
            }
            dirty = state.baseline.as_ref().is_some_and(|baseline| !same_fields(baseline, draft));
            if dirty {
                section.blocks.push(Block::Note { text: "Unsaved upload limits".into() });
            } else if state.saved {
                section.blocks.push(Block::Success { text: "Upload limits saved.".into() });
            }
            section.actions.push(Action::new("save", "Save upload limits", Variant::Primary).enabled(dirty && draft.valid() && !pending && state.error.is_none()));
            section.actions.push(Action::new("reload", if dirty { "Reload and discard edits" } else { "Reload settings" }, Variant::Secondary).enabled(!pending));
        }
        None => section.actions.push(Action::new("reload", "Retry loading upload limits", Variant::Secondary).enabled(!pending)),
    }
    PanelView { sections: vec![section], dirty, ..Default::default() }
}

/// Owner and server-version checks; the panel says why instead of editing.
fn refusal(bootstrap: &Bootstrap) -> Option<PanelView> {
    let mut section = Section::new("relay-uploads", "Uploads", Some("File allowances for this community."));
    if !owner(bootstrap) {
        section.blocks.push(Block::Note { text: "Only the server owner can change upload limits.".into() });
    } else if !bootstrap.capabilities.iter().any(|capability| capability == "upload-policy-v1") {
        section.blocks.push(Block::Note {
            text: "Update this server to configure upload limits and role allowances. Its current file limit still applies.".into(),
        });
    } else {
        return None;
    }
    Some(PanelView { sections: vec![section], ..Default::default() })
}

fn chosen(core: &Core, community: Option<&str>) -> Result<(Bootstrap, String), ApiError> {
    let (bootstrap, url) = super::selected(core, community)
        .ok_or_else(|| ApiError::new(relay_fluxer_bridge::relay_host::ErrorCode::NotSignedIn, "Connect to a community first."))?;
    Ok((bootstrap.clone(), url.to_owned()))
}

pub(super) fn get(core: &mut Core, community: Option<&str>, guild_id: Option<&str>) -> Result<PanelView, ApiError> {
    let (bootstrap, url) = chosen(core, community)?;
    if let Some(view) = refusal(&bootstrap) {
        return Ok(view);
    }
    let key = scope(&bootstrap);
    let mut state = UPLOADS.with(|all| all.borrow_mut().remove(&key)).unwrap_or_default();
    state.guild_id = guild_id.map(str::to_owned);
    if state.draft.is_none() && state.pending.is_none() && state.error.is_none() {
        if let Err(error) = request(core, &bootstrap.server_id, &url, &mut state, None) {
            state.error = Some(error.message.clone());
        }
    }
    let result = view(&bootstrap, &state);
    UPLOADS.with(|all| all.borrow_mut().insert(key, state));
    Ok(result)
}

pub(super) fn input(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let (bootstrap, _) = chosen(core, community)?;
    if refusal(&bootstrap).is_some() {
        return Err(ApiError::field("field", "Only the server owner can change upload limits."));
    }
    let field = params.get("field").and_then(Value::as_str).unwrap_or_default();
    let value = params.get("value").and_then(Value::as_str).unwrap_or_default();
    let bytes = || value.parse::<u64>().map_err(|_| ApiError::field(field, "Choose a size from the list."));
    UPLOADS.with(|all| {
        let mut all = all.borrow_mut();
        let state = all.get_mut(&scope(&bootstrap)).ok_or_else(|| ApiError::field("field", "Reload the page first."))?;
        if state.pending.is_some() {
            return Err(ApiError::field(field, "Wait for the current request."));
        }
        let draft = state.draft.as_mut().ok_or_else(|| ApiError::field("field", "Reload the page first."))?;
        match field {
            "max_file_bytes" => draft.max_file_bytes = bytes()?,
            "default_file_bytes" => draft.default_file_bytes = bytes()?,
            _ => {
                let role = field.strip_prefix("role:").filter(|id| bootstrap.roles.iter().any(|role| role.id == *id));
                let role = role.ok_or_else(|| ApiError::field("field", "Unknown role."))?;
                if value == "default" {
                    draft.role_limits.remove(role);
                } else {
                    draft.role_limits.insert(role.to_owned(), bytes()?);
                }
            }
        }
        state.saved = false;
        Ok(view(&bootstrap, state))
    })
}

pub(super) fn action(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let (bootstrap, url) = chosen(core, community)?;
    if let Some(view) = refusal(&bootstrap) {
        return Ok(view);
    }
    let action = params.get("action").and_then(Value::as_str).unwrap_or_default();
    let key = scope(&bootstrap);
    let mut state = UPLOADS.with(|all| all.borrow_mut().remove(&key)).unwrap_or_default();
    let result = (|| {
        if state.pending.is_some() {
            return Err(ApiError::field("action", "Wait for the current request."));
        }
        match action {
            // Fluxer's unsaved-changes bar sends "save" and "discard".
            "reload" | "discard" => request(core, &bootstrap.server_id, &url, &mut state, None),
            "save" => {
                let draft = state.draft.clone().filter(|draft| {
                    draft.valid() && state.baseline.as_ref().is_some_and(|baseline| !same_fields(baseline, draft))
                });
                let draft = draft.ok_or_else(|| ApiError::field("action", "Nothing to save."))?;
                if state.error.is_some() {
                    return Err(ApiError::field("action", "Reload before saving."));
                }
                request(core, &bootstrap.server_id, &url, &mut state, Some(draft))
            }
            "remove_unavailable" => {
                if let Some(draft) = state.draft.as_mut() {
                    draft.role_limits.retain(|id, _| bootstrap.roles.iter().any(|role| &role.id == id));
                }
                Ok(())
            }
            _ => Err(ApiError::field("action", "Unknown button.")),
        }
    })();
    let view = view(&bootstrap, &state);
    UPLOADS.with(|all| all.borrow_mut().insert(key, state));
    result.map(|()| view)
}

/// Answers to the panel's requests; redraws the open page.
pub(super) fn on_update(core: &mut Core, update: &Update) {
    let (request_id, answer) = match update {
        Update::AdminResult { request_id, data } => (*request_id, Ok(data)),
        Update::RequestFailed { request_id, error } => (*request_id, Err(error.clone())),
        _ => return,
    };
    let found = UPLOADS.with(|all| {
        let mut all = all.borrow_mut();
        let (key, state) = all.iter_mut().find(|(_, state)| state.pending.is_some_and(|(id, _)| id == request_id))?;
        let (_, saving) = state.pending.take()?;
        match answer.and_then(|data| decode(data, state.submitted.as_ref())) {
            Ok(policy) => {
                state.saved = saving;
                state.submitted = None;
                state.baseline = Some(policy.clone());
                state.draft = Some(policy);
                state.error = None;
            }
            Err(error) => state.error = Some(error),
        }
        Some((key.clone(), state.guild_id.clone()))
    });
    let Some((key, guild_id)) = found else { return };
    let server_id = key.split('|').next().unwrap_or_default().to_owned();
    let Some(bootstrap) = core.server(&server_id).cloned() else { return };
    let view = UPLOADS.with(|all| all.borrow().get(&key).map(|state| view(&bootstrap, state)));
    if let Some(view) = view {
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("panel", super::panels::event(PANEL, guild_id.as_deref(), &view)).to_json());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owner_bootstrap() -> Bootstrap {
        let mut bootstrap = Bootstrap::default();
        bootstrap.user.role = "admin".into();
        bootstrap.capabilities = vec!["upload-policy-v1".into()];
        bootstrap
    }

    #[test]
    fn only_the_owner_of_an_updated_server_edits() {
        let mut bootstrap = owner_bootstrap();
        assert!(refusal(&bootstrap).is_none());
        bootstrap.capabilities.clear();
        assert!(refusal(&bootstrap).is_some());
        let mut member = owner_bootstrap();
        member.user.role = "member".into();
        member.permissions = relay_protocol::PERMISSION_ADMIN;
        assert!(refusal(&member).is_some(), "a delegated admin permission is not ownership");
    }

    #[test]
    fn save_is_offered_only_for_a_valid_change() {
        let policy = UploadPolicy { max_file_bytes: 25 * MIB, ..Default::default() };
        let mut state = Uploads { baseline: Some(policy.clone()), draft: Some(policy), ..Default::default() };
        let save = |state: &Uploads| view(&owner_bootstrap(), state).sections[0].actions.iter().find(|a| a.id == "save").unwrap().enabled;
        assert!(!save(&state));
        state.draft.as_mut().unwrap().default_file_bytes = 5 * MIB;
        assert!(save(&state));
        assert!(view(&owner_bootstrap(), &state).dirty);
        state.draft.as_mut().unwrap().default_file_bytes = 30 * MIB;
        assert!(!save(&state), "default above the maximum");
    }

    #[test]
    fn a_reply_must_acknowledge_the_exact_revision() {
        let sent = UploadPolicy { revision: 9, max_file_bytes: 25 * MIB, ..Default::default() };
        let mut reply = sent.clone();
        assert!(decode(&serde_json::to_value(&reply).unwrap(), Some(&sent)).is_err());
        reply.revision += 1;
        assert!(decode(&serde_json::to_value(&reply).unwrap(), Some(&sent)).is_ok());
    }
}
