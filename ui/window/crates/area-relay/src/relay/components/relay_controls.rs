// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/components/RelayControls.tsx

use host::relay::RelayError;
use ui::relay_dialogs::{self, Refusal};
pub use ui::relay_dialogs::{format_number, ChoiceRow, FlowOption, LevelMeter, Note, SliderRow};
use ui::Trans;
use view::prelude::*;

/// A text of the catalogue.
pub fn said(text: impl Into<Str>) -> Node {
    let text = text.into();
    jsx! { <Trans>{text}</Trans> }
}

/// Values and labels to choose from.
pub fn choices(options: &[(&'static str, &'static str)]) -> Vec<FlowOption> {
    options.iter().map(|&(value, label)| choice(value.into(), label.into())).collect()
}
pub fn choice(value: Str, label: Str) -> FlowOption {
    FlowOption { value, label, ..FlowOption::default() }
}

/// The core's refusal for one field, under the control that sent it.
#[component]
pub fn FieldError(error: Option<RelayError>, field: Option<Str>) -> Node {
    let error = error.map(|RelayError { message, field, .. }| Refusal { message, field });
    jsx! { <relay_dialogs::FieldError error={error} field={field} /> }
}
