// SPDX-License-Identifier: AGPL-3.0-or-later

mod api_errors;
mod field;
#[allow(clippy::module_inception)]
mod form;
mod form_input;
mod form_switch;
mod meaningful_form_value;
mod remote_form_reset;
mod use_form;

pub use api_errors::{extract_error_message, handle_error, push_api_error_modal, use_form_submit};
pub use field::{CanBeEmpty, Field, FieldError, FieldName, Rules};
pub use form::Form;
pub use form_input::{Input, RenderInputArgs, Textarea};
pub use form_switch::Switch;
pub use meaningful_form_value::set_meaningful_form_value;
pub use remote_form_reset::{use_remote_form_reset, RemoteFormReset, RemoteFormResetReason};
pub use use_form::{use_form, Controlled, FormHandle, SetValue};
