//! "Backup and recovery" on the Encryption tab (R7, R8), as the classic
//! `history_transfer_ui.rs` and `history_backup_ui.rs`:
//!
//! * moving history to a new PC with a one-time transfer code
//!   (`e2ee.transfer.*`, event `e2ee.transfer`);
//! * history backups with their own passphrase (`e2ee.backup.*`, event
//!   `e2ee.backup`), read page by page with `e2ee.backup.messages`.
//!
//! The transfer code and the passphrase must be seen or typed by the person,
//! so they pass through the page once; Rust keeps them in `Zeroizing` and the
//! page keeps no copy. Keys and the history itself never leave Rust: the page
//! only gets the saved messages it shows, one page at a time.

use super::super::Core;
use super::selected;
use crate::history_transfer::{Code, CAPABILITY};
use crate::network::{Command, CommandOrigin, Update};
use crate::recovery::{BackupResult, HistoryArchive};
use relay_fluxer_bridge::relay_host::dispatch::param_str;
use relay_fluxer_bridge::relay_host::{ApiError, Dispatcher, ErrorCode, Outgoing};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use zeroize::Zeroizing;

const PAGE: usize = 50;

#[derive(Default)]
struct Transfer {
    origin: Option<CommandOrigin>,
    generated: Option<Zeroizing<String>>,
    pending: Option<u64>,
    sending: bool,
    cancel: Arc<AtomicBool>,
    result: Option<Result<String, String>>,
}

impl Drop for Transfer {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

impl Transfer {
    fn for_origin(origin: Option<CommandOrigin>) -> Self {
        let mut fresh = Self::default();
        fresh.origin = origin;
        fresh
    }

    fn finish(&mut self, id: u64, result: Result<String, String>) -> bool {
        if self.pending != Some(id) {
            return false;
        }
        self.pending = None;
        if result.is_ok() {
            self.generated = None;
        }
        self.result = Some(result);
        true
    }
}

/// A file dialog runs on its own thread; the passphrase waits here for it.
struct Picking {
    export: bool,
    origin: Option<CommandOrigin>,
    password: Zeroizing<String>,
    chosen: mpsc::Receiver<Option<PathBuf>>,
}

#[derive(Default)]
struct Backup {
    picking: Option<Picking>,
    pending: Option<u64>,
    result: Option<Result<String, String>>,
    archive: Option<HistoryArchive>,
}

impl Backup {
    fn finish(&mut self, id: u64, result: Result<BackupResult, String>) -> bool {
        if self.pending != Some(id) {
            return false;
        }
        self.pending = None;
        self.result = Some(match result {
            Ok(BackupResult::Saved(count)) => {
                Ok(format!("History backup saved · {count} records. Keep its passphrase somewhere safe."))
            }
            Ok(BackupResult::Opened(archive)) => {
                let count = archive.entries.len();
                self.archive = Some(archive);
                Ok(format!("History backup opened · {count} records. Your current device and conversations are unchanged."))
            }
            Err(error) => Err(error),
        });
        true
    }

    fn view(&self) -> Value {
        json!({
            "pending": self.pending.is_some() || self.picking.is_some(),
            "result": outcome(&self.result),
            "opened": self.archive.as_ref().map(|archive| json!({
                "created_at": archive.created_at,
                "records": archive.entries.len(),
                "server_id": archive.source.server_id,
                "user_id": archive.source.user_id,
            })),
        })
    }
}

thread_local! {
    static TRANSFER: RefCell<Transfer> = RefCell::new(Transfer::default());
    static BACKUP: RefCell<Backup> = RefCell::new(Backup::default());
}

fn outcome(result: &Option<Result<String, String>>) -> Value {
    match result {
        Some(Ok(text)) => json!({ "ok": true, "message": text }),
        Some(Err(text)) => json!({ "ok": false, "message": text }),
        None => Value::Null,
    }
}

pub(super) fn register(d: &mut Dispatcher<Core>) {
    d.register("e2ee.transfer.get", transfer_get)
        .register("e2ee.transfer.start", transfer_start)
        .register("e2ee.transfer.receive", |core, _| transfer_run(core, None))
        .register("e2ee.transfer.approve", |core, params| {
            let code = param_str(params, "code")?;
            transfer_run(core, Some(Zeroizing::new(code.to_owned())))
        })
        .register("e2ee.transfer.cancel", transfer_cancel)
        .register("e2ee.backup.status", |_, _| Ok(BACKUP.with(|b| b.borrow().view())))
        .register("e2ee.backup.create", |core, params| backup_pick(core, params, true))
        .register("e2ee.backup.open", |core, params| backup_pick(core, params, false))
        .register("e2ee.backup.messages", backup_messages)
        .register("e2ee.backup.close", backup_close);
}

// ---- transfer -----------------------------------------------------------------

/// The signed-in community the Encryption tab is about, and whether its server
/// can carry a transfer.
fn transfer_origin(core: &Core) -> Result<CommandOrigin, &'static str> {
    let (bootstrap, url) = selected(core, None).ok_or("Sign in and open Friends or a community to transfer its history.")?;
    if !bootstrap.capabilities.iter().any(|c| c == CAPABILITY) {
        return Err("Update this server before transferring history between PCs.");
    }
    Ok(super::origin_of(bootstrap, url))
}

/// A transfer belongs to one community and account; another one starts fresh.
fn with_transfer<R>(core: &Core, run: impl FnOnce(&mut Transfer, Result<CommandOrigin, &'static str>) -> R) -> R {
    let origin = transfer_origin(core);
    TRANSFER.with(|t| {
        let mut t = t.borrow_mut();
        if t.origin != origin.clone().ok() {
            *t = Transfer::for_origin(origin.clone().ok());
        }
        run(&mut t, origin)
    })
}

fn transfer_view(t: &Transfer, origin: &Result<CommandOrigin, &'static str>) -> Value {
    json!({
        "available": origin.is_ok(),
        "unavailable_reason": origin.as_ref().err(),
        "code": t.generated.as_ref().map(|code| code.as_str()),
        "pending": t.pending.is_some(),
        "sending": t.sending,
        "result": outcome(&t.result),
    })
}

fn transfer_get(core: &mut Core, _: &Value) -> Result<Value, ApiError> {
    Ok(with_transfer(core, |t, origin| transfer_view(t, &origin)))
}

fn push_transfer(core: &Core) {
    let view = with_transfer(core, |t, origin| transfer_view(t, &origin));
    crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("e2ee.transfer", view).to_json());
}

fn transfer_start(core: &mut Core, _: &Value) -> Result<Value, ApiError> {
    with_transfer(core, |t, origin| {
        origin.map_err(ApiError::not_available)?;
        if t.pending.is_some() {
            return Err(ApiError::new(ErrorCode::Busy, "A transfer is already running."));
        }
        let code = Code::generate().map_err(ApiError::failed)?;
        t.generated = Some(code.display());
        t.result = None;
        Ok(())
    })?;
    push_transfer(core);
    Ok(json!({}))
}

/// `entered`: the code typed on the original PC (send); None receives with the
/// code this PC showed.
fn transfer_run(core: &mut Core, entered: Option<Zeroizing<String>>) -> Result<Value, ApiError> {
    let request_id = core.request_id();
    let send = entered.is_some();
    let command = with_transfer(core, |t, origin| {
        let origin = origin.map_err(ApiError::not_available)?;
        if t.pending.is_some() {
            return Err(ApiError::new(ErrorCode::Busy, "A transfer is already running."));
        }
        let code = match entered {
            Some(code) => {
                Code::parse(&code).map_err(|error| ApiError::field("code", error))?;
                code
            }
            None => Zeroizing::new(
                t.generated
                    .as_ref()
                    .ok_or_else(|| ApiError::bad_request("Choose This is my new PC first."))?
                    .to_string(),
            ),
        };
        t.cancel = Arc::new(AtomicBool::new(false));
        t.pending = Some(request_id);
        t.sending = send;
        t.result = None;
        Ok(Command::HistoryTransfer { origin, request_id, code, send, cancel: t.cancel.clone() })
    })?;
    let Command::HistoryTransfer { origin, .. } = &command else { unreachable!() };
    let server_id = origin.server_id.clone();
    if let Err(refused) = core.on_server(&server_id, command) {
        let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.").to_owned();
        TRANSFER.with(|t| t.borrow_mut().finish(request_id, Err(message)));
    }
    push_transfer(core);
    Ok(json!({}))
}

fn transfer_cancel(core: &mut Core, _: &Value) -> Result<Value, ApiError> {
    with_transfer(core, |t, _| {
        // Dropping the old state sets its cancel flag.
        *t = Transfer::for_origin(t.origin.clone());
    });
    push_transfer(core);
    Ok(json!({}))
}

// ---- backup -------------------------------------------------------------------

fn push_backup(core: &Core) {
    let view = BACKUP.with(|b| b.borrow().view());
    crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("e2ee.backup", view).to_json());
}

/// Checks the passphrase, then asks where the backup goes (or which one to
/// open) in a Windows dialog on its own thread.
fn backup_pick(core: &mut Core, params: &Value, export: bool) -> Result<Value, ApiError> {
    let password = Zeroizing::new(param_str(params, "passphrase")?.to_owned());
    if !crate::recovery::password_valid(&password) {
        return Err(ApiError::field("passphrase", "Use at least 12 characters."));
    }
    let origin = selected(core, None).map(|(bootstrap, url)| super::origin_of(bootstrap, url));
    if export {
        if origin.is_none() {
            return Err(ApiError::new(ErrorCode::NotSignedIn, "Connect to a community to create a backup."));
        }
        if !super::own_device_known() {
            return Err(ApiError::not_available("This PC's encryption is not ready yet. Try again in a moment."));
        }
    }
    BACKUP.with(|b| {
        let mut b = b.borrow_mut();
        if b.pending.is_some() || b.picking.is_some() {
            return Err(ApiError::new(ErrorCode::Busy, "A history backup is still being processed."));
        }
        let (tx, chosen) = mpsc::channel();
        let wake = core.repaint_context().clone();
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new().add_filter("Relay history backup", &["relay-history"]);
            let path = if export {
                dialog.set_file_name("Relay-history.relay-history").save_file()
            } else {
                dialog.pick_file()
            };
            let _ = tx.send(path);
            wake.request_repaint();
        });
        b.result = None;
        b.picking = Some(Picking { export, origin, password, chosen });
        Ok(())
    })?;
    push_backup(core);
    Ok(json!({}))
}

fn backup_messages(_: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let query = params.get("query").and_then(Value::as_str).unwrap_or_default().to_lowercase();
    let page = params.get("page").and_then(Value::as_u64).unwrap_or(0) as usize;
    BACKUP.with(|b| {
        let b = b.borrow();
        let archive = b.archive.as_ref().ok_or_else(|| ApiError::bad_request("No history backup is open."))?;
        Ok(messages_page(archive, &query, page))
    })
}

fn messages_page(archive: &HistoryArchive, query: &str, page: usize) -> Value {
    let matches: Vec<_> = archive
        .entries
        .iter()
        .filter(|row| {
            row.envelope.action.is_none()
                && (query.is_empty()
                    || row.envelope.content.to_lowercase().contains(query)
                    || row.envelope.scope.to_lowercase().contains(query)
                    || row.author.user_id.to_lowercase().contains(query))
        })
        .collect();
    let rows: Vec<Value> = matches
        .iter()
        .skip(page.saturating_mul(PAGE))
        .take(PAGE)
        .map(|row| {
            json!({
                "sequence": row.sequence,
                "content": row.envelope.content,
                "attachments": row.envelope.attachments.iter().map(|file| file.name.clone()).collect::<Vec<_>>(),
                "author_id": row.author.user_id,
                "scope": row.envelope.scope,
            })
        })
        .collect();
    json!({ "total": matches.len(), "page": page, "rows": rows })
}

fn backup_close(core: &mut Core, _: &Value) -> Result<Value, ApiError> {
    BACKUP.with(|b| b.borrow_mut().archive = None);
    push_backup(core);
    Ok(json!({}))
}

// ---- core ---------------------------------------------------------------------

pub(super) fn tick(core: &mut Core) {
    let picked = BACKUP.with(|b| {
        let mut b = b.borrow_mut();
        let chosen = match b.picking.as_ref().map(|p| p.chosen.try_recv()) {
            Some(Ok(chosen)) => chosen,
            Some(Err(mpsc::TryRecvError::Disconnected)) => None,
            _ => return None,
        };
        let picking = b.picking.take()?;
        Some((picking, chosen))
    });
    let Some((picking, chosen)) = picked else {
        return;
    };
    if let Some(path) = chosen {
        let request_id = core.request_id();
        BACKUP.with(|b| b.borrow_mut().pending = Some(request_id));
        let Picking { export, origin, password, .. } = picking;
        let command = Command::HistoryBackup { origin: origin.clone(), path, password, export, request_id };
        let sent = match &origin {
            Some(origin) => core.on_server(&origin.server_id.clone(), command),
            None => core.send(command),
        };
        if let Err(refused) = sent {
            let message = refused.body.get("message").and_then(Value::as_str).unwrap_or("Relay is busy. Try again.").to_owned();
            BACKUP.with(|b| b.borrow_mut().finish(request_id, Err(message)));
        }
    }
    push_backup(core);
}

pub(super) fn on_update(core: &mut Core, update: &Update) {
    match update {
        Update::HistoryTransferred { request_id, result, .. } => {
            if TRANSFER.with(|t| t.borrow_mut().finish(*request_id, result.clone())) {
                push_transfer(core);
            }
        }
        Update::HistoryBackup { request_id, result, .. } => {
            if !BACKUP.with(|b| b.borrow().pending == Some(*request_id)) {
                return;
            }
            let result = match result {
                Ok(BackupResult::Saved(count)) => Ok(BackupResult::Saved(*count)),
                Ok(BackupResult::Opened(archive)) => Ok(BackupResult::Opened(archive.clone())),
                Err(error) => Err(error.clone()),
            };
            if BACKUP.with(|b| b.borrow_mut().finish(*request_id, result)) {
                push_backup(core);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_transfer_answers_are_ignored_and_success_forgets_the_code() {
        let mut t = Transfer::default();
        t.generated = Some(Zeroizing::new("code".into()));
        t.pending = Some(4);
        assert!(!t.finish(3, Ok("stale".into())));
        assert_eq!(t.pending, Some(4));
        assert!(t.finish(4, Err("retry".into())));
        assert!(t.generated.is_some(), "a failure keeps the code for another try");
        t.pending = Some(5);
        assert!(t.finish(5, Ok("received".into())));
        assert!(t.generated.is_none());
        let cancel = t.cancel.clone();
        drop(t);
        assert!(cancel.load(Ordering::Acquire), "closing cancels a running transfer");
    }

    #[test]
    fn backup_view_reports_results_without_secrets() {
        let mut b = Backup { pending: Some(2), ..Backup::default() };
        assert!(b.finish(2, Ok(BackupResult::Saved(9))));
        let view = b.view();
        assert_eq!(view["pending"], false);
        assert_eq!(view["result"]["ok"], true);
        assert!(view["result"]["message"].as_str().unwrap().contains("9 records"));
        assert!(view["opened"].is_null());
        assert!(!b.finish(3, Err("late".into())));
    }
}
