// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/RelayStartup.ts

//! Runs once the window or the start page is on screen. Relay can ask the page to open a screen, for
//! example joining for a relay:// link that started Relay. The request waits in the core until the page takes it.

use super::screens::{self, Completed, OnDone};
use super::state::flow_types::{FlowKind, Params};
use super::state::relay_connection::relay_connection;
use host::relay;
use serde::Deserialize;
use std::cell::{Cell, RefCell};

thread_local! {
    static STARTED: Cell<bool> = const { Cell::new(false) };
    static COMPLETER: RefCell<Option<OnDone>> = const { RefCell::new(None) };
}

/// Set by the start screen while nobody is signed in, so that links and
/// invitations from the clipboard sign the window in when their dialog ends.
pub fn set_start_login_completer(completer: Option<OnDone>) {
    COMPLETER.with(|kept| kept.replace(completer));
}

pub fn start_relay() {
    if STARTED.get() || !relay::is_connected() {
        return;
    }
    STARTED.set(true);
    super::settings::relay_restart::watch_restart();
    relay_connection().start();
    ::state::slots::START_CALL_NOTICES.call(());
    std::mem::forget(relay::on_topic("screens", |_| take()));
    take();
}

fn take() {
    #[derive(Deserialize)]
    struct ScreenRequest {
        kind: FlowKind,
        #[serde(default)]
        params: Params,
    }
    view::spawn(async {
        let Ok(Some(asked)) = relay::invoke::<Option<ScreenRequest>>("screens.take", &()).await else { return };
        let done: OnDone = OnDone::new(|done| match COMPLETER.with(|kept| kept.borrow().clone()) {
            Some(completer) => completer.call(done),
            None => Completed::Nothing,
        });
        screens::open_flow(&asked.kind, asked.params, Some(done));
    });
}

