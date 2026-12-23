// SPDX-License-Identifier: AGPL-3.0-or-later
// From handleFileButtonClick and handleUploadMessageAsFile in LexicalChannelTextareaContent.tsx

use crate::utils::attachment_permission_utils::{may_attach_files, show_upload_error};
use crate::utils::file_picker_utils::open_file_picker;
use state::app::user_limits::get_max_attachments_per_message;
use state::messaging::composer_key::ComposerKey;
use state::messaging::upload::file_upload_utils::{convert_text_to_file, handle_file_upload};
use state::Channel;
use std::rc::Rc;
use view::prelude::*;

type TextThen = (Str, Callback<()>);

/// Asks for files; and makes a file of a text, after which the callback runs.
pub fn use_composer_files(
    channel: Rc<Channel>,
    key: ComposerKey,
    attachment_count: usize,
    input_disabled: bool,
    focus: Callback<()>,
) -> (Callback<()>, Callback<TextThen>) {
    let max_attachments = get_max_attachments_per_message() as usize;
    let on_files = use_latest(with!((channel, key) move |files: Vec<_>| {
        if files.is_empty() || !may_attach_files(&channel) {
            return;
        }
        view::spawn(with!((key, focus, channel) async move {
            match handle_file_upload(channel.id, files, attachment_count, max_attachments, Some(key)).await {
                Ok(()) => focus.call(()),
                Err(error) => show_upload_error(&error),
            }
        }));
    }));
    let upload = use_latest(move |(): ()| {
        if !input_disabled {
            open_file_picker(true, None, with!((on_files) move |files| on_files.call(files)));
        }
    });
    let as_file = use_latest(move |(text, then): TextThen| {
        if input_disabled || !may_attach_files(&channel) {
            return;
        }
        view::spawn(with!((key, channel) async move {
            match convert_text_to_file(channel.id, &text, attachment_count, max_attachments, Some(key)).await {
                Ok(()) => then.call(()),
                Err(error) => show_upload_error(&error),
            }
        }));
    });
    (upload, as_file)
}
