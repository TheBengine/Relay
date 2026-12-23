// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/state/AccountEntry.ts

use super::flow_types::FlowView;
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccountIntent {
    SignIn,
    Register,
}

/// One explicit click on the start page. What the core says again must never
/// reopen the browser or start another connection after a failed attempt.
pub struct AccountEntry(Cell<Option<&'static str>>);

impl AccountEntry {
    pub fn new(intent: Option<AccountIntent>) -> Self {
        Self(Cell::new(intent.map(|intent| match intent {
            AccountIntent::SignIn => "sign_in",
            AccountIntent::Register => "register",
        })))
    }

    pub fn cancel(&self) {
        self.0.set(None);
    }

    /// The action to run by itself, if the step has it.
    pub fn take(&self, view: &FlowView) -> Option<&'static str> {
        let next = self.0.get()?;
        let available =
            |id: &str| view.actions.iter().any(|a| *a.id == *id && a.enabled && !a.busy && a.confirm.is_none());
        // A restored account can already be on the destination step.
        if available("friends") {
            self.0.set(None);
            return Some("friends");
        }
        if next == "friends" || !available(next) {
            return None;
        }
        self.0.set(Some("friends"));
        Some(next)
    }
}
