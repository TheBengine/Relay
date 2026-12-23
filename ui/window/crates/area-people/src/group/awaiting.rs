// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the group windows share, and the requests of `InviteCommands`.

use base::{Id, Str};
use host::http::{self, with_relay_reason, Error};
use serde_json::{json, Value};
use state::app::endpoints;
use state::slots::{self, Toast};
use ui::dialogs::alerts;
use view::prelude::*;

pub use shared::form_work::form_work;
pub use state::user::account_limit_utils::{block_if_account_limited, handle_account_limited_error};

/// ui/commands/ToastCommands.ts
pub fn toast_success(text: Str) {
    slots::TOAST.call(Toast { kind: "success", text });
}

/// Relay's own reason for the last refusal, if it gave one, stands in place of `message`.
pub fn show_generic_error_modal(title: Str, message: Str) {
    show_error_modal_with(title, with_relay_reason(message).into_node());
}
pub fn show_error_modal_with(title: Str, message: Node) {
    alerts::show_generic_error_modal(Some(title), message);
}
pub fn show_generic_error_modal_later(title: Str, message: Str) {
    view::set_timeout(0, move || show_generic_error_modal(title, message));
}

/// invite/commands/InviteCommands.tsx
pub async fn create_invite(channel_id: Id, params: Value) -> Result<base::wire::Invite, Error> {
    http::post(endpoints::channel_invites(channel_id)).json(&params).send().await
}
pub async fn list_invites(channel_id: Id) -> Result<Vec<base::wire::Invite>, Error> {
    http::get(endpoints::channel_invites(channel_id)).send().await
}
pub async fn remove_invite(code: &str) -> Result<(), Error> {
    http::delete(endpoints::invite(code)).done().await
}
/// An invite that lasts a day.
pub fn one_day() -> Value {
    json!({ "max_age": 86400 })
}
