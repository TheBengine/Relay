// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/components/RelayBlocks.tsx

//! What dialogs and panels are drawn with that Relay's core describes: `ui::relay_dialogs` with the core's own types.

use crate::relay::state::flow_types::{FlowBlock, FlowField};
use serde_json::Value;
use ui::relay_dialogs::{self, FlowValue};
use view::prelude::*;

#[component]
pub fn Block(block: FlowBlock) -> Node {
    jsx! { <relay_dialogs::Block block={relay_dialogs::FlowBlock::from(block)} /> }
}

/// One value the core asks for; what is entered goes to it at once (`on_input`: which field, what).
#[component]
pub fn Field(
    field: FlowField,
    on_input: Callback<(Str, Value)>,
    /// Enter in a text field, after what was typed is sent.
    on_enter: Option<Callback>,
    auto_focus: bool,
) -> Node {
    let input = move |(id, value): (Str, FlowValue)| {
        let value = match value {
            FlowValue::Text(text) => text.as_str().into(),
            FlowValue::Bool(on) => on.into(),
            FlowValue::Number(number) => number.into(),
        };
        on_input.call((id, value));
    };
    jsx! { <relay_dialogs::Field field={relay_dialogs::FlowField::from(field)} onInput={input} onEnter={on_enter} autoFocus={auto_focus} /> }
}
