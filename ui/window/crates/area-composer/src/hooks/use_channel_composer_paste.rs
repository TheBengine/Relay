// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/useChannelComposerPaste.tsx

use super::use_channel_composer_global_shortcuts::{is_on_a_message, is_something_else_open};
use crate::utils::attachment_permission_utils::{may_attach_files, show_upload_error};
use crate::utils::clipboard_file_paste_utils::{get_clipboard_data_files, read_clipboard_image_files};
use crate::utils::paste_segment_utils::detect_pasted_segments;
use editor::composer::composer_clipboard::{
    get_composer_clipboard_text_plain, insert_composer_pasted_text, parse_composer_clipboard_slice, FLUXER_COMPOSER_CLIPBOARD_MIME,
};
use editor::composer::composer_handle::ComposerHandle;
use editor::core::commands::{Priority, PASTE};
use editor::core::update::{add_tag, tag};
use editor::core::wide::Wide;
use state::messaging::composer_key::ComposerKey;
use state::messaging::upload::file_upload_utils::{convert_text_to_file, handle_file_upload};
use state::messaging::upload::LocalFile;
use state::{chat_input_settings, Channel};
use std::rc::Rc;
use ui_base::utils::input_focus::{can_focus_textarea, safe_focus};
use view::prelude::*;
use wasm_bindgen::JsCast;

#[derive(Clone)]
pub struct ChannelComposerPaste {
    pub channel: Rc<Channel>,
    pub attachment_key: ComposerKey,
    pub handle: Ref<Option<ComposerHandle>>,
    pub editable: Ref<Option<HtmlElement>>,
    pub is_focused: bool,
    pub max_message_length: i32,
    pub max_attachments: usize,
    pub attachment_count: usize,
    pub input_disabled: bool,
}

/// `isDialogPasteTarget`
fn is_dialog_paste_target(event: &web_sys::Event) -> bool {
    let target = event.target().and_then(|target| target.dyn_into::<web_sys::Element>().ok());
    target.is_some_and(|target| matches!(target.closest("[role=\"dialog\"], [aria-modal=\"true\"]"), Ok(Some(_))))
}

impl ChannelComposerPaste {
    fn paste_files(&self, files: Vec<LocalFile>) {
        let Self { channel, attachment_key, max_attachments, attachment_count, .. } = self.clone();
        if !may_attach_files(&channel) {
            return;
        }
        view::spawn(async move {
            let uploaded = handle_file_upload(channel.id, files, attachment_count, max_attachments, Some(attachment_key)).await;
            if let Err(error) = uploaded {
                show_upload_error(&error);
            }
        });
    }

    /// More than a message may hold becomes a file.
    fn paste_as_file(&self, text: String) {
        let Self { channel, attachment_key, max_attachments, attachment_count, .. } = self.clone();
        if !may_attach_files(&channel) {
            return;
        }
        view::spawn(async move {
            let made = convert_text_to_file(channel.id, &text, attachment_count, max_attachments, Some(attachment_key)).await;
            if let Err(error) = made {
                show_upload_error(&error);
            }
        });
    }

    /// Whether it was dealt with here.
    fn paste(&self, event: &web_sys::Event) -> bool {
        let Some(event) = event.dyn_ref::<web_sys::ClipboardEvent>() else { return false };
        if self.input_disabled {
            event.prevent_default();
            return true;
        }
        let Some(data) = event.clipboard_data() else { return false };
        let files = get_clipboard_data_files(&data);
        if !files.is_empty() {
            event.prevent_default();
            self.paste_files(files);
            return true;
        }
        let text = data.get_data("text/plain").unwrap_or_default();
        if text.is_empty() {
            let this = self.clone();
            view::spawn(async move {
                let files = read_clipboard_image_files().await;
                if !files.is_empty() {
                    this.paste_files(files);
                }
            });
            return false;
        }
        let own = parse_composer_clipboard_slice(&data.get_data(FLUXER_COMPOSER_CLIPBOARD_MIME).unwrap_or_default());
        let is_own = own.as_ref().and_then(get_composer_clipboard_text_plain);
        let has_own = is_own.is_some();
        let wide = is_own.unwrap_or_else(|| Wide::from(text.as_str()));
        if wide.len() > self.max_message_length {
            event.prevent_default();
            self.paste_as_file(wide.text());
            return true;
        }
        if has_own {
            return false;
        }
        let Some(handle) = self.handle.get() else { return false };
        let segments = detect_pasted_segments(&wide, self.channel.guild_id);
        if !insert_composer_pasted_text(
            &wide,
            &segments,
            chat_input_settings().render_composer_as_plain_text(),
            handle.markdown_parser_flags(),
        ) {
            return false;
        }
        add_tag(tag::PASTE);
        event.prevent_default();
        true
    }

    /// Text that is pasted while the focus is elsewhere on the page.
    fn paste_from_elsewhere(&self, event: &web_sys::ClipboardEvent) {
        if event.default_prevented() || self.input_disabled || self.is_focused || is_dialog_paste_target(event) {
            return;
        }
        let Some(element) = self.editable.get().filter(|element| can_focus_textarea(Some(element))) else { return };
        if is_something_else_open() || is_on_a_message() {
            return;
        }
        let Some(data) = event.clipboard_data() else { return };
        if !get_clipboard_data_files(&data).is_empty() || data.get_data("text/plain").unwrap_or_default().is_empty() {
            return;
        }
        safe_focus(&element, true);
        if let Some(handle) = self.handle.get() {
            handle.focus();
            handle.editor().dispatch(PASTE, event.clone().into());
        }
    }
}

pub fn use_channel_composer_paste(paste: ChannelComposerPaste) {
    let handle = paste.handle;
    let on_paste = use_latest(with!((paste) move |event: web_sys::Event| rx::untracked(|| paste.paste(&event))));
    let on_window_paste =
        use_latest(move |event: web_sys::ClipboardEvent| rx::untracked(|| paste.paste_from_elsewhere(&event)));
    use_effect((), move || {
        let handle = handle.get()?;
        let window = Listener::new(&dom::window(), "paste", move |event: web_sys::ClipboardEvent| on_window_paste.call(event));
        let off = handle.editor().on_command(PASTE, Priority::High, move |event| on_paste.call(event.clone()));
        Some(move || drop((window, off)))
    });
}
