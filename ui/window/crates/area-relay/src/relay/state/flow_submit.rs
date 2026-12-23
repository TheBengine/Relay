// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/state/FlowSubmit.ts

//! Enter in a dialog. The main button often opens only when Relay has seen
//! the last thing typed, so Enter waits a moment for that.

use super::flow_types::{FlowField, FlowVariant, FlowView};
use view::Str;

const STEP_MS: f64 = 30.0;
const TRIES: u32 = 15;

/// The text field a dialog starts in.
pub fn first_text_field(view: Option<&FlowView>) -> Option<Str> {
    let mut fields = view?.fields.iter();
    fields.find(|field| matches!(field, FlowField::Text(_) | FlowField::Password(_))).map(|field| field.id().clone())
}

/// Runs the dialog's main action once it is enabled; gives up when it stays closed.
pub async fn submit_when_ready(current: impl Fn() -> Option<FlowView>, run: impl FnOnce(Str)) -> bool {
    for _ in 0..TRIES {
        let main = current().and_then(|view| view.actions.into_iter().find(|a| a.variant == FlowVariant::Primary));
        let Some(main) = main.filter(|main| !main.busy) else { return false };
        if main.enabled {
            run(main.id);
            return true;
        }
        host::timers::sleep(STEP_MS).await;
    }
    false
}
