// SPDX-License-Identifier: AGPL-3.0-or-later

//! Small stand-ins for what other packages do not have yet. A method of a store itself goes before one of a trait here.

use base::constants::api_error_codes::api_error_codes as codes;
use base::{tr, Id, Str};
use host::http::{self, with_relay_reason, Error};
use serde_json::{json, Value};
use shared::confirm_modal::ConfirmModal;
use state::app::endpoints;
use state::slots::{self, Toast};
use state::users;
use ui::commands::modal_commands;
use view::prelude::*;

pub use shared::form_work::form_work;

/// ui/commands/ToastCommands.ts
pub fn toast_success(text: Str) {
    slots::TOAST.call(Toast { kind: "success", text });
}

/// app/components/alerts/GenericErrorModal.tsx
pub fn show_generic_error_modal(title: Str, message: Str) {
    let message = with_relay_reason(message);
    show_error_modal_with(title, jsx! { <>{message}</> });
}
pub fn show_error_modal_with(title: Str, message: Node) {
    modal_commands::push(move || jsx! { <ConfirmModal title={title.clone()} description={message.clone()} /> });
}
/// `window.setTimeout(() => ..., 0)` around it.
pub fn show_generic_error_modal_later(title: Str, message: Str) {
    view::set_timeout(0, move || show_generic_error_modal(title, message));
}

/// user/utils/AccountLimitUtils.ts
pub fn show_account_limited_modal(server_message: Option<Str>) {
    let own = tr!("Messaging is paused on your account. Check your email for a quick step to continue.");
    show_generic_error_modal(tr!("Messaging is paused"), server_message.filter(|text| !text.is_empty()).unwrap_or(own));
}
pub fn handle_account_limited_error(error: &Error) -> bool {
    let limited = error.has_code(codes::ACCOUNT_LIMITED);
    if limited {
        show_account_limited_modal(error.message.clone());
    }
    limited
}
pub fn block_if_account_limited() -> bool {
    let limited = rx::untracked(|| users().get_current_user()).is_some_and(|user| user.is_account_limited());
    if limited {
        show_account_limited_modal(None);
    }
    limited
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
