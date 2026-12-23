// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/copy-link/index.ts

use crate::commands::text_copy_commands;
use std::future::Future;
use std::pin::Pin;
use view::prelude::*;

type Copying = Pin<Box<dyn Future<Output = bool>>>;

/// Copies the text and answers if that worked. The source leaves the toast out unless asked for it.
pub fn use_copy_link_handler(text: Option<Str>, suppress_toast: bool) -> Callback<(), Copying> {
    use_callback((text.clone(), suppress_toast), move |()| {
        let text = text.clone().filter(|text| !text.is_empty());
        Box::pin(async move {
            match text {
                Some(text) => text_copy_commands::copy(&text, suppress_toast).await,
                None => false,
            }
        }) as Copying
    })
}
