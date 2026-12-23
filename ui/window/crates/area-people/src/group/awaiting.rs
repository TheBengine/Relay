// SPDX-License-Identifier: AGPL-3.0-or-later

//! Small stand-ins for what other packages do not have yet. A method of a store itself goes before one of a trait here.

use base::constants::api_error_codes::api_error_codes as codes;
use base::{tr, Id, Str};
use host::http::{self, with_relay_reason, Error};
use serde_json::{json, Value};
use shared::confirm_modal::ConfirmModal;
use state::app::endpoints;
use state::messaging::favorites::FavoritesStore;
use state::read_state::read_states::ReadStatesStore;
use state::slots::{self, Toast};
use state::users;
use std::future::Future;
use ui::commands::modal_commands;
use ui::components::form::{FieldError, FormHandle};
use ui::utils::{work, Work};
use view::prelude::*;

/// read_state/state/ReadStates.ts and read_state/commands/ReadStateCommands.ts
pub trait AwaitedReadStates {
    fn has_unread(&self, _channel_id: Id) -> bool {
        false
    }
    fn ack(&self, _channel_id: Id, _immediate: bool, _force: bool) {}
}
impl AwaitedReadStates for ReadStatesStore {}

/// messaging/state/Favorites.ts
pub trait AwaitedFavorites {
    fn has_channel(&self, _channel_id: Id) -> bool {
        false
    }
    fn add_channel(&self, _channel_id: Id, _guild_id: Id, _parent_id: Option<Id>) {}
    fn remove_channel(&self, _channel_id: Id) {}
}
impl AwaitedFavorites for FavoritesStore {}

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

/// app/hooks/useFormSubmit.ts and lib/forms/index.tsx (`handleError`); `fields` are the names of the form's fields.
pub fn form_work<T: Clone + PartialEq + 'static>(
    form: FormHandle<T>,
    default_field: &'static str,
    fields: &'static [&'static str],
    sent: impl Future<Output = Result<(), Error>> + 'static,
) -> Work {
    work(async move {
        let Err(error) = sent.await else { return };
        if error.is_aborted() {
            return;
        }
        for (field, message) in messages_of_fields(&error, default_field, fields) {
            form.set_error(field, FieldError::server(message));
        }
    })
}

fn messages_of_fields(error: &Error, default_field: &'static str, fields: &'static [&'static str]) -> Vec<(&'static str, Str)> {
    if error.body.is_none() {
        return vec![(default_field, tr!("An unexpected error occurred. Try again."))];
    }
    let given = if error.has_code(codes::INVALID_FORM_BODY) { error.field_errors() } else { Vec::new() };
    if given.is_empty() {
        return error.message.clone().filter(|text| !text.is_empty()).map(|text| (default_field, text)).into_iter().collect();
    }
    by_field(given, default_field, fields)
}

/// What is about no field of the form stands at the default one, each text once.
fn by_field(given: Vec<(Str, Str)>, default_field: &'static str, fields: &'static [&'static str]) -> Vec<(&'static str, Str)> {
    let mut known: Vec<(&'static str, String)> = Vec::new();
    let mut add = |field: &'static str, message: &str| match known.iter_mut().find(|(name, _)| *name == field) {
        Some((_, text)) => {
            text.push(' ');
            text.push_str(message);
        }
        None => known.push((field, message.to_owned())),
    };
    let mut unknown: Vec<Str> = Vec::new();
    for (path, message) in given {
        match fields.iter().find(|field| **field == &*path) {
            Some(field) => add(field, &message),
            None if !unknown.contains(&message) => unknown.push(message),
            None => {}
        }
    }
    for message in unknown {
        add(default_field, &message);
    }
    known.into_iter().map(|(field, text)| (field, text.into())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_messages_at_their_fields() {
        let given = [("name", "Too long."), ("other", "No."), ("name", "Not nice."), ("more", "No.")];
        let given = given.map(|(path, text)| (Str::Static(path), Str::Static(text))).to_vec();
        assert_eq!(by_field(given, "icon", &["name", "icon"]), [("name", "Too long. Not nice.".into()), ("icon", "No.".into())]);
    }
}
