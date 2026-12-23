// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useFormSubmit.ts and lib/forms/index.tsx (`handleError`)

use base::constants::api_error_codes::api_error_codes as codes;
use base::{tr, Str};
use host::http::Error;
use std::future::Future;
use ui::components::form::{FieldError, FormHandle};
use ui::utils::{work, Work};

/// `fields` are the names of the form's fields.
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
