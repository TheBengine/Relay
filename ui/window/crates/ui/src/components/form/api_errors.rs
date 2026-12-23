// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/forms/index.tsx and src/features/app/hooks/useFormSubmit.ts

use super::field::FieldError;
use super::use_form::FormHandle;
use crate::dialogs::alerts::show_generic_error_modal;
use crate::utils::{work, Work};
use base::tr;
use host::http::Error;
use std::future::Future;
use view::prelude::*;

const INVALID_FORM_BODY: &str = "INVALID_FORM_BODY";

fn unexpected() -> Str {
    tr!("An unexpected error occurred. Try again.")
}

/// The texts without repeats, in one line.
fn joined(messages: impl Iterator<Item = Str>) -> Str {
    let mut unique: Vec<Str> = Vec::new();
    messages.for_each(|message| if !unique.contains(&message) { unique.push(message) });
    unique.iter().map(Str::as_str).collect::<Vec<_>>().join(" ").into()
}

/// The server's own words, or that something unexpected happened.
pub fn extract_error_message(error: &Error) -> Str {
    if error.body.is_none() {
        return unexpected();
    }
    if error.has_code(INVALID_FORM_BODY) {
        let messages = joined(error.field_errors().into_iter().map(|(_, message)| message));
        if !messages.is_empty() {
            return messages;
        }
    }
    error.message.clone().filter(|message| !message.is_empty()).unwrap_or_else(unexpected)
}

/// Without a title it is "Something went wrong".
pub fn push_api_error_modal(error: &Error, title: Option<Str>) {
    if !error.is_aborted() {
        show_generic_error_modal(title, extract_error_message(error));
    }
}

/// Sets the server's errors at their fields; what is about no field of `fields` stands at `default_field`.
pub fn handle_error<T: Clone + PartialEq + 'static>(form: FormHandle<T>, error: &Error, fields: &[&'static str], default_field: &'static str) {
    let wrong = if error.has_code(INVALID_FORM_BODY) { error.field_errors() } else { Vec::new() };
    if wrong.is_empty() {
        form.set_error(default_field, FieldError::server(extract_error_message(error)));
        return;
    }
    let named = |path: &str| fields.iter().copied().find(|field| *field == path);
    for field in fields {
        let own = |path: &str| named(path) == Some(*field);
        let mut messages: Vec<Str> = wrong.iter().filter(|(path, _)| own(path)).map(|(_, message)| message.clone()).collect();
        if *field == default_field {
            let unknown = joined(wrong.iter().filter(|(path, _)| named(path).is_none()).map(|(_, message)| message.clone()));
            messages.extend(Some(unknown).filter(|unknown| !unknown.is_empty()));
        }
        if !messages.is_empty() {
            let message = messages.iter().map(Str::as_str).collect::<Vec<_>>().join(" ");
            form.set_error(*field, FieldError::server(message));
        }
    }
}

/// `useFormSubmit`: what sends the form and shows at its fields what the server refused. `fields` are all its names.
pub fn use_form_submit<T, Sent>(
    form: FormHandle<T>,
    fields: &'static [&'static str],
    default_error_field: &'static str,
    on_submit: impl Fn(T) -> Sent + 'static,
) -> Callback
where
    T: Clone + PartialEq + 'static,
    Sent: Future<Output = Result<(), Error>> + 'static,
{
    let on_submit = use_latest(on_submit);
    Callback::new(move |()| {
        for (name, error) in untracked_errors(form) {
            if error.is_server {
                form.clear_error(name);
            }
        }
        let on_submit = on_submit.clone();
        let send = Callback::new(move |values: T| -> Work {
            let sent = on_submit.call(values);
            work(async move {
                if let Err(error) = sent.await {
                    if !error.is_aborted() {
                        handle_error(form, &error, fields, default_error_field);
                    }
                }
            })
        });
        view::spawn(form.handle_submit(send));
    })
}

fn untracked_errors<T: Clone + PartialEq + 'static>(form: FormHandle<T>) -> Vec<(Str, FieldError)> {
    rx::untracked(|| form.errors()).into_iter().collect()
}
