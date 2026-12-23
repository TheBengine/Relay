// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/forms/index.tsx `handleError` and features/app/hooks/useFormSubmit.ts

use base::constants::api_error_codes::api_error_codes;
use base::tr;
use host::http::Error;
use std::future::Future;
use ui::components::form::{FieldError, FormHandle};
use ui::utils::{work, Work};
use view::prelude::*;

/// Shows what the server says at the fields it is about, the rest at `default_field`.
/// `fields`: the fields of the form by the server's names.
pub fn show_form_error<T: Clone + PartialEq + 'static>(form: FormHandle<T>, error: &Error, default_field: &'static str, fields: &[&'static str]) {
    if error.is_aborted() {
        return;
    }
    let reasons = error.field_errors();
    if !error.has_code(api_error_codes::INVALID_FORM_BODY) || reasons.is_empty() {
        let message = error.message.clone().unwrap_or_else(|| tr!("An unexpected error occurred. Try again."));
        return form.set_error(default_field, FieldError::server(message));
    }
    let mut messages: Vec<(&'static str, Vec<Str>)> = Vec::new();
    for (path, message) in reasons {
        let field = fields.iter().copied().find(|field| **field == *path).unwrap_or(default_field);
        match messages.iter_mut().find(|(known, _)| *known == field) {
            Some((_, all)) if all.contains(&message) => {}
            Some((_, all)) => all.push(message),
            None => messages.push((field, vec![message])),
        }
    }
    for (field, all) in messages {
        form.set_error(field, FieldError::server(all.join(" ")));
    }
}

/// `useFormSubmit`: what a form does when it is sent, with the server's errors shown in it.
pub fn form_submit<T: Clone + PartialEq + 'static, Sent: Future<Output = Result<(), Error>> + 'static>(
    form: FormHandle<T>,
    default_field: &'static str,
    fields: &'static [&'static str],
    on_submit: impl Fn(T) -> Sent + 'static,
) -> Callback {
    let submit = form.submit(move |values| -> Work {
        let sent = on_submit(values);
        work(async move {
            if let Err(error) = sent.await {
                show_form_error(form, &error, default_field, fields);
            }
        })
    });
    Callback::new(move |()| {
        let from_server: Vec<Str> = form.errors().into_iter().filter(|(_, error)| error.is_server).map(|(name, _)| name).collect();
        from_server.into_iter().for_each(|name| form.clear_error(name));
        submit.run();
    })
}
