//! The Backups panel (`panel: "backups"`, row R47) in Server settings: the
//! egui "Community backups" section (`admin_ui.rs` backup_settings_ui) as a
//! Rust panel. Save a backup to this PC (Relay opens the save dialog and
//! writes the file), create one on the server, list them, and restore one
//! after a confirmation. Administrators only, as in egui.

use super::super::Core;
use crate::network::{AdminMethod, Command, Update};
use crate::relay_web::panel::{Action, Block, Choice, Field, PanelView, Row, Section, Variant};
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode, Outgoing};
use relay_protocol::{Bootstrap, PERMISSION_ADMIN};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;

pub(super) const PANEL: &str = "backups";
const PATH: &str = "/api/admin/backups";

#[derive(Clone, Copy, PartialEq)]
enum Asked {
    List,
    Create,
    Restore,
}

#[derive(Default)]
struct Backups {
    guild_id: Option<String>,
    list: Option<Vec<Value>>,
    restore_id: String,
    pending: Option<(u64, Asked)>,
    /// The save dialog is open, or the file is being written.
    saving: Option<SaveJob>,
    error: Option<String>,
    notice: Option<String>,
}

enum SaveJob {
    Choosing(mpsc::Receiver<Option<PathBuf>>),
    Writing(String),
}

thread_local! {
    static BACKUPS: RefCell<HashMap<String, Backups>> = RefCell::new(HashMap::new());
}

fn scope(bootstrap: &Bootstrap) -> String {
    format!("{}|{}", bootstrap.server_id, bootstrap.user.id)
}

fn date(value: &Value) -> String {
    value
        .as_u64()
        .and_then(|seconds| chrono::DateTime::from_timestamp(seconds as i64, 0))
        .map(|date| date.with_timezone(&chrono::Local).format("%d %b %Y %H:%M").to_string())
        .unwrap_or_else(|| "Unknown date".into())
}

fn size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else {
        format!("{} KB", bytes.div_ceil(1024))
    }
}

fn friendly(error: String) -> String {
    if error == relay_protocol::CONFIRMATION_REQUIRED {
        "Relay must confirm it's you first. Sign in to this community again, then try once more within ten minutes.".into()
    } else {
        error
    }
}

fn view(bootstrap: &Bootstrap, state: &Backups) -> PanelView {
    let mut section = Section::new("relay-backups", "Community backups", Some("Back up accounts, messages and uploaded files together."));
    if !bootstrap.has_permission(PERMISSION_ADMIN) {
        section.blocks.push(Block::Note { text: "Only administrators can make or restore backups.".into() });
        return PanelView { sections: vec![section], ..Default::default() };
    }
    section.blocks.push(Block::Note {
        text: "A server backup preserves encrypted messages but cannot restore a PC's private encryption keys. To read old messages on another PC, use Encryption → Backup and recovery.".into(),
    });
    if let Some(error) = &state.error {
        section.blocks.push(Block::Error { text: error.clone() });
    }
    if let Some(notice) = &state.notice {
        section.blocks.push(Block::Success { text: notice.clone() });
    }
    let busy = state.pending.is_some() || state.saving.is_some();
    match (&state.pending, &state.saving) {
        (Some((_, Asked::Create)), _) => section.blocks.push(Block::Status { text: "Creating a backup on the server…".into(), busy: true }),
        (Some((_, Asked::Restore)), _) => section.blocks.push(Block::Status { text: "Restoring…".into(), busy: true }),
        (Some((_, Asked::List)), _) => section.blocks.push(Block::Status { text: "Loading backups…".into(), busy: true }),
        (_, Some(SaveJob::Writing(_))) => section.blocks.push(Block::Status { text: "Saving the backup to this PC…".into(), busy: true }),
        _ => {}
    }
    section.actions.push(Action::new("save_to_pc", "Save backup to this PC", Variant::Primary).enabled(!busy));
    section.actions.push(Action::new("create", "Create backup on server", Variant::Secondary).enabled(!busy));
    section.actions.push(Action::new("refresh", "Refresh", Variant::Secondary).enabled(!busy));
    let list = state.list.clone().unwrap_or_default();
    if state.list.as_ref().is_some_and(Vec::is_empty) {
        section.blocks.push(Block::Text { text: "There are no backups on the server yet.".into() });
    }
    for backup in &list {
        section.rows.push(Row {
            id: backup["id"].as_str().unwrap_or_default().to_owned(),
            title: date(&backup["created_at"]),
            meta: Some(size(backup["bytes"].as_u64().unwrap_or_default())),
            badge: None,
            actions: Vec::new(),
        });
    }
    let mut restore = Section::new(
        "relay-backups-restore",
        "Restore a server backup",
        Some("Restoring replaces this community and signs everyone out. The server saves a recovery backup first."),
    );
    restore.advanced = true;
    let mut options = vec![Choice { value: String::new(), label: "Choose a backup".into(), description: None, disabled: true }];
    options.extend(list.iter().filter_map(|backup| {
        let id = backup["id"].as_str()?;
        Some(Choice {
            value: id.to_owned(),
            label: format!("{} · {}", date(&backup["created_at"]), size(backup["bytes"].as_u64().unwrap_or_default())),
            description: None,
            disabled: false,
        })
    }));
    restore.fields.push(Field::Select { id: "restore_id".into(), label: "Backup".into(), value: state.restore_id.clone(), options });
    restore.actions.push(
        Action::new("restore", "Restore community", Variant::Danger)
            .enabled(!busy && !state.restore_id.is_empty())
            .confirm(
                "Replace this community?",
                "Replace this community with the selected backup. Everyone is signed out; the server saves a recovery backup first.",
                "Restore community",
                None,
            ),
    );
    PanelView { sections: vec![section, restore], ..Default::default() }
}

fn chosen(core: &Core, community: Option<&str>) -> Result<(Bootstrap, String), ApiError> {
    let (bootstrap, url) = super::selected(core, community)
        .ok_or_else(|| ApiError::new(ErrorCode::NotSignedIn, "Connect to a community first."))?;
    Ok((bootstrap.clone(), url.to_owned()))
}

fn send(core: &mut Core, server_id: &str, command: Command) -> Result<(), ApiError> {
    core.on_server(server_id, command).map_err(|refused| {
        let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.");
        ApiError::new(ErrorCode::Busy, message)
    })
}

fn admin(core: &mut Core, bootstrap: &Bootstrap, url: &str, state: &mut Backups, asked: Asked) -> Result<(), ApiError> {
    let origin = super::origin_of(bootstrap, url);
    let request_id = core.request_id();
    let (method, path, body) = match asked {
        Asked::List => (AdminMethod::Get, PATH.to_owned(), Value::Null),
        Asked::Create => (AdminMethod::Post, PATH.to_owned(), Value::Null),
        Asked::Restore => (
            AdminMethod::Post,
            "/api/admin/restore".to_owned(),
            json!({"backup_id": state.restore_id, "confirm_server_id": bootstrap.server_id}),
        ),
    };
    send(core, &bootstrap.server_id, Command::Admin { origin, method, path, body, request_id })?;
    state.pending = Some((request_id, asked));
    state.error = None;
    state.notice = None;
    Ok(())
}

fn with_state<R>(
    core: &mut Core,
    community: Option<&str>,
    run: impl FnOnce(&mut Core, &Bootstrap, &str, &mut Backups) -> Result<R, ApiError>,
) -> Result<PanelView, ApiError> {
    let (bootstrap, url) = chosen(core, community)?;
    if !bootstrap.has_permission(PERMISSION_ADMIN) {
        return Ok(view(&bootstrap, &Backups::default()));
    }
    let key = scope(&bootstrap);
    let mut state = BACKUPS.with(|all| all.borrow_mut().remove(&key)).unwrap_or_default();
    let result = run(core, &bootstrap, &url, &mut state);
    let view = view(&bootstrap, &state);
    BACKUPS.with(|all| all.borrow_mut().insert(key, state));
    result.map(|_| view)
}

pub(super) fn get(core: &mut Core, community: Option<&str>, guild_id: Option<&str>) -> Result<PanelView, ApiError> {
    let guild_id = guild_id.map(str::to_owned);
    with_state(core, community, |core, bootstrap, url, state| {
        state.guild_id = guild_id;
        if state.list.is_none() && state.pending.is_none() && state.error.is_none() {
            if let Err(error) = admin(core, bootstrap, url, state, Asked::List) {
                state.error = Some(error.message.clone());
            }
        }
        Ok(())
    })
}

pub(super) fn input(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let field = params.get("field").and_then(Value::as_str).unwrap_or_default().to_owned();
    let value = params.get("value").and_then(Value::as_str).unwrap_or_default().to_owned();
    with_state(core, community, |_, _, _, state| {
        if field != "restore_id" {
            return Err(ApiError::field("field", "Unknown setting."));
        }
        let known = state.list.iter().flatten().any(|backup| backup["id"].as_str() == Some(value.as_str()));
        if !known {
            return Err(ApiError::field("restore_id", "Choose a backup from the list."));
        }
        state.restore_id = value;
        Ok(())
    })
}

pub(super) fn action(core: &mut Core, community: Option<&str>, params: &Value) -> Result<PanelView, ApiError> {
    let action = params.get("action").and_then(Value::as_str).unwrap_or_default().to_owned();
    let wake = core.repaint_context().clone();
    with_state(core, community, |core, bootstrap, url, state| {
        if state.pending.is_some() || state.saving.is_some() {
            return Err(ApiError::field("action", "Wait for the current step."));
        }
        match action.as_str() {
            "refresh" => admin(core, bootstrap, url, state, Asked::List),
            "create" => admin(core, bootstrap, url, state, Asked::Create),
            "restore" if !state.restore_id.is_empty() => admin(core, bootstrap, url, state, Asked::Restore),
            "save_to_pc" => {
                // Relay opens the save dialog on its own thread; the page never
                // names a path.
                let (sender, receiver) = mpsc::channel();
                std::thread::spawn(move || {
                    let path = rfd::FileDialog::new()
                        .set_file_name("relay-backup.sqlite3")
                        .add_filter("Relay backup", &["sqlite3"])
                        .save_file();
                    let _ = sender.send(path);
                    wake.request_repaint();
                });
                state.saving = Some(SaveJob::Choosing(receiver));
                state.error = None;
                state.notice = None;
                Ok(())
            }
            _ => Err(ApiError::field("action", "Unknown button.")),
        }
    })
}

fn redraw(core: &mut Core, key: &str) {
    let server_id = key.split('|').next().unwrap_or_default().to_owned();
    let Some(bootstrap) = core.server(&server_id).cloned() else { return };
    let found = BACKUPS.with(|all| all.borrow().get(key).map(|state| (view(&bootstrap, state), state.guild_id.clone())));
    if let Some((view, guild_id)) = found {
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("panel", super::panels::event(PANEL, guild_id.as_deref(), &view)).to_json());
    }
}

/// The save dialog's answer: send `SaveBackup` on that community.
pub(super) fn tick(core: &mut Core) {
    let picked = BACKUPS.with(|all| {
        let mut all = all.borrow_mut();
        for (key, state) in all.iter_mut() {
            let Some(SaveJob::Choosing(receiver)) = &state.saving else { continue };
            match receiver.try_recv() {
                Ok(path) => return Some((key.clone(), path)),
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => return Some((key.clone(), None)),
            }
        }
        None
    });
    let Some((key, path)) = picked else { return };
    let server_id = key.split('|').next().unwrap_or_default().to_owned();
    let result = match path {
        None => Ok(None),
        Some(path) => {
            let operation_id = crate::network::operation_id();
            send(core, &server_id, Command::SaveBackup { path, operation_id: operation_id.clone() }).map(|()| Some(operation_id))
        }
    };
    BACKUPS.with(|all| {
        if let Some(state) = all.borrow_mut().get_mut(&key) {
            state.saving = None;
            match result {
                Ok(Some(operation_id)) => state.saving = Some(SaveJob::Writing(operation_id)),
                Ok(None) => {}
                Err(error) => state.error = Some(error.message.clone()),
            }
        }
    });
    redraw(core, &key);
}

pub(super) fn on_update(core: &mut Core, update: &Update) {
    let key = BACKUPS.with(|all| {
        let mut all = all.borrow_mut();
        let pending_of = |state: &Backups, id: u64| state.pending.is_some_and(|(pending, _)| pending == id);
        let writing_of = |state: &Backups, op: &str| matches!(&state.saving, Some(SaveJob::Writing(id)) if id == op);
        let (key, state) = match update {
            Update::AdminResult { request_id, .. } | Update::RequestFailed { request_id, .. } => {
                all.iter_mut().find(|(_, state)| pending_of(state, *request_id))?
            }
            Update::BackupSaved { operation_id, .. } | Update::BackupFailed { operation_id, .. } => {
                all.iter_mut().find(|(_, state)| writing_of(state, operation_id))?
            }
            _ => return None,
        };
        match update {
            Update::AdminResult { data, .. } => {
                let (_, asked) = state.pending.take()?;
                match asked {
                    Asked::List => state.list = Some(data.as_array().cloned().unwrap_or_default()),
                    Asked::Create => {
                        state.notice = Some("Backup created on the server.".into());
                        state.list = None;
                    }
                    Asked::Restore => {
                        state.notice = Some("The community was restored. Everyone was signed out.".into());
                        state.restore_id.clear();
                    }
                }
            }
            Update::RequestFailed { error, .. } => {
                state.pending = None;
                state.error = Some(friendly(error.clone()));
            }
            Update::BackupSaved { path, .. } => {
                state.saving = None;
                state.notice = Some(format!("Backup saved: {}", path.file_name().unwrap_or_default().to_string_lossy()));
            }
            Update::BackupFailed { error, cancelled, .. } => {
                state.saving = None;
                if !cancelled {
                    state.error = Some(friendly(error.clone()));
                }
            }
            _ => {}
        }
        Some(key.clone())
    });
    let Some(key) = key else { return };
    // A new backup shows up in the list: read it again.
    let reload = BACKUPS.with(|all| all.borrow().get(&key).is_some_and(|state| state.list.is_none() && state.pending.is_none()));
    if reload {
        let server_id = key.split('|').next().unwrap_or_default().to_owned();
        let url = core.server_url(&server_id).map(str::to_owned);
        let bootstrap = core.server(&server_id).cloned();
        if let (Some(url), Some(bootstrap)) = (url, bootstrap) {
            let mut state = BACKUPS.with(|all| all.borrow_mut().remove(&key)).unwrap_or_default();
            if let Err(error) = admin(core, &bootstrap, &url, &mut state, Asked::List) {
                state.error = Some(error.message.clone());
            }
            BACKUPS.with(|all| all.borrow_mut().insert(key.clone(), state));
        }
    }
    redraw(core, &key);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn admin_bootstrap() -> Bootstrap {
        let mut bootstrap = Bootstrap::default();
        bootstrap.user.role = "admin".into();
        bootstrap
    }

    #[test]
    fn restore_needs_a_chosen_backup_and_asks_first() {
        let mut state = Backups { list: Some(vec![json!({"id": "b1", "created_at": 0, "bytes": 2048})]), ..Default::default() };
        let restore = |state: &Backups| view(&admin_bootstrap(), state).sections[1].actions[0].clone();
        assert!(!restore(&state).enabled);
        state.restore_id = "b1".into();
        let action = restore(&state);
        assert!(action.enabled && action.confirm.is_some());
        assert_eq!(view(&admin_bootstrap(), &state).sections[0].rows.len(), 1);
    }

    #[test]
    fn members_see_only_why() {
        let v = view(&Bootstrap::default(), &Backups::default());
        assert!(v.sections.len() == 1 && v.sections[0].actions.is_empty());
    }
}
