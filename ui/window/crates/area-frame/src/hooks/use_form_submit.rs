// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useFormSubmit.ts

use crate::awaiting::user_area::SubmittedForm;
use host::http::Error;
use std::future::Future;
use view::prelude::*;

pub struct FormSubmit {
    pub handle_submit: Callback<()>,
    pub is_submitting: bool,
}

/// `default_error_field` shows what the server says about no field of the form; `path_map` renames its fields.
pub fn use_form_submit<T: 'static, Sent: Future<Output = Result<(), Error>> + 'static>(
    form: impl SubmittedForm<T>,
    default_error_field: &'static str,
    path_map: &'static [(&'static str, &'static str)],
    on_submit: impl Fn(T) -> Sent + 'static,
) -> FormSubmit {
    let on_submit = use_latest(on_submit);
    let handle_submit = Callback::new(move |()| {
        form.clear_server_errors();
        let Some(data) = form.begin() else { return };
        let sent = on_submit.call(data);
        view::spawn(async move {
            if let Err(error) = sent.await {
                if !error.is_aborted() {
                    form.handle_error(&error, default_error_field, path_map);
                }
            }
            form.end();
        });
    });
    FormSubmit { handle_submit, is_submitting: form.is_submitting() }
}
