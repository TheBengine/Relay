//! The Updates panel (`panel.get/input/action` with `panel: "updates"`, row
//! R61) in the relay-web window. It runs the same update controller as the
//! classic window (`crate::app::update_ui::Controller`): the same checks,
//! the same rules for when a download or a restart may start, and the same
//! automatic schedule, read from the shared `automatic_update_checks`
//! preference.
//!
//! The controller needs to know about calls, hosting and work in progress.
//! Calls come from the media engine, hosting and "busy" from Relay's core
//! updates. Unsent drafts are not counted: the page keeps its own drafts and
//! they survive a restart.

use super::super::{media, Core};
use crate::update_ui::Controller;
use crate::network::Update;
use crate::relay_web::panel::PanelView;
use relay_fluxer_bridge::relay_host::{ApiError, ErrorCode, Outgoing};
use serde_json::Value;
use std::cell::RefCell;

pub(super) const PANEL: &str = "updates";

struct Updates {
    controller: Controller,
    /// This PC runs a community server: an update must not cut friends off
    /// without the person choosing it.
    hosting: bool,
    /// Relay's core reported work that an update must not interrupt.
    busy: bool,
    /// The view last sent to the page, to push only real changes.
    last: Option<PanelView>,
}

thread_local! {
    // A server can be restored before the first panel tick.
    static HOSTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static UPDATES: RefCell<Option<Updates>> = const { RefCell::new(None) };
}

fn automatic_checks() -> bool {
    media::prefs_get::<bool>("automatic_update_checks").unwrap_or(true)
}

fn in_call() -> bool {
    media::if_engine(|engine| engine.is_active() || engine.is_starting()).unwrap_or(false)
}

fn with<R>(core: &Core, run: impl FnOnce(&mut Updates, bool) -> R) -> R {
    UPDATES.with(|cell| {
        let mut cell = cell.borrow_mut();
        let updates = cell.get_or_insert_with(|| Updates {
            controller: Controller::new(core.repaint_context()),
            hosting: HOSTING.with(|v| v.get()),
            busy: false,
            last: None,
        });
        let busy = updates.busy || core.network().update_busy();
        run(updates, busy)
    })
}

fn view(updates: &Updates, busy: bool) -> PanelView {
    updates.controller.web_panel_with_auto(in_call(), updates.hosting, busy, automatic_checks())
}

pub(super) fn get(core: &Core) -> PanelView {
    with(core, |updates, busy| view(updates, busy))
}

/// `panel.input`: only the automatic-check switch.
pub(super) fn input(core: &Core, params: &Value) -> Result<PanelView, ApiError> {
    let field = params.get("field").and_then(Value::as_str).unwrap_or_default();
    if field != "automatic_update_checks" {
        return Err(ApiError::field("field", "This setting cannot be changed here."));
    }
    let value = params
        .get("value")
        .and_then(Value::as_bool)
        .ok_or_else(|| ApiError::field(field, "Expected on or off."))?;
    media::prefs_set(field, &value)
        .map_err(|error| ApiError::new(ErrorCode::Failed, format!("Could not save: {error}")))?;
    Ok(get(core))
}

/// `panel.action`: a button of the panel, with the controller's own checks.
pub(super) fn action(core: &Core, params: &Value) -> Result<PanelView, ApiError> {
    let action = params.get("action").and_then(Value::as_str).unwrap_or_default().to_owned();
    let ctx = core.repaint_context().clone();
    with(core, |updates, busy| {
        let hosting = updates.hosting;
        updates.controller.web_action(&ctx, &action, in_call(), hosting, busy)?;
        Ok(view(updates, busy))
    })
}

/// The person did something in the page (a REST request or a Relay call).
/// The automatic restart waits for two minutes without this.
pub(super) fn note_input() {
    UPDATES.with(|cell| {
        if let Some(updates) = cell.borrow_mut().as_mut() {
            updates.controller.note_input();
        }
    });
}

pub(super) fn on_update(update: &Update) {
    UPDATES.with(|cell| {
        let mut cell = cell.borrow_mut();
        match update {
            Update::LocalReady { .. }
            | Update::LocalRestored { .. }
            | Update::IrohReady { .. }
            | Update::HandoverHostReady { .. } => HOSTING.with(|v| v.set(true)),
            Update::LocalStopped => HOSTING.with(|v| v.set(false)),
            Update::Busy(busy) => {
                if let Some(updates) = cell.as_mut() { updates.busy = *busy; }
                return;
            }
            _ => return,
        }
        if let Some(updates) = cell.as_mut() {
            updates.hosting = HOSTING.with(|v| v.get());
        }
    });
}

/// Every pass of the bridge loop: the controller's schedule, downloads and
/// (on Windows) the installer handoff; pushes the panel when it changed.
/// When the handoff starts, the window closes like the classic one does.
pub(super) fn tick(core: &mut Core) {
    let ctx = core.repaint_context().clone();
    let busy_core = core.network().update_busy();
    let (exit, changed, hold) = UPDATES.with(|cell| {
        let mut cell = cell.borrow_mut();
        let updates = cell.get_or_insert_with(|| Updates {
            controller: Controller::new(&ctx),
            hosting: HOSTING.with(|v| v.get()),
            busy: false,
            last: None,
        });
        let busy = updates.busy || busy_core;
        let calling = in_call();
        let automatic = automatic_checks();
        let exit = updates.controller.tick(&ctx, calling, updates.hosting, busy, automatic, || {
            core.network.poll_shutdown()
        });
        let current = updates.controller.web_panel_with_auto(calling, updates.hosting, busy, automatic);
        let changed = (updates.last.as_ref() != Some(&current)).then(|| {
            updates.last = Some(current.clone());
            current
        });
        (exit, changed, updates.controller.preparing_install())
    });
    if exit {
        // The verified installer has taken over and waits for this process
        // to end; Relay's connection is already closed. The bridge saves its
        // state, stops and closes the window.
        core.quit();
        return;
    }
    // A verified download can begin handoff: hold new network commands.
    core.network().set_update_hold(hold);
    if let Some(view) = changed {
        crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("panel", super::panels::event(PANEL, None, &view)).to_json());
    }
}
