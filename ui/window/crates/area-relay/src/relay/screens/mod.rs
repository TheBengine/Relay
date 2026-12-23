// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/screens/index.ts

//! How the rest of the window opens a screen that only Relay has.

mod open_place;
mod relay_account_start;

pub use open_place::{open_place, Place};
pub use relay_account_start::RelayAccountStart;

use super::modals::FlowModal;
use super::state::account_entry::AccountIntent;
use super::state::flow_types::{FlowKind, Params};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use ui::commands::modal_commands;
use view::prelude::*;

/// What a finished dialog's opener does about it.
pub enum Completed {
    /// There is no sign-in to wait for.
    Nothing,
    /// Answers whether the window is signed in now.
    SigningIn(Pin<Box<dyn Future<Output = bool>>>),
}

/// Told what a finished dialog hands over. Two are equal when they are the same one.
#[derive(Clone)]
pub struct OnDone(Rc<dyn Fn(Params) -> Completed>);
impl PartialEq for OnDone {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl OnDone {
    pub fn new(run: impl Fn(Params) -> Completed + 'static) -> Self {
        Self(Rc::new(run))
    }
    pub fn call(&self, done: Params) -> Completed {
        (self.0)(done)
    }
}

/// A dialog the core drives: `join`, `invite`, `host_setup`, `handover`, `relay_account`, `password_reset`,
/// `sign_in`, `keep_place`.
pub fn open_flow(kind: &str, params: Params, on_done: Option<OnDone>) {
    show_flow(kind.to_string().into(), params, on_done, None);
}

/// Only a click on the start page may open the browser by itself.
pub fn open_account(intent: AccountIntent, on_done: OnDone) {
    show_flow("relay_account".into(), Params::new(), Some(on_done), Some(intent));
}

fn show_flow(kind: FlowKind, params: Params, on_done: Option<OnDone>, account_intent: Option<AccountIntent>) {
    let params = Rc::new(params);
    modal_commands::push(move || jsx! {
        <FlowModal kind={kind.clone()} params={params.clone()} onDone={on_done.clone()} accountIntent={account_intent} />
    });
}
