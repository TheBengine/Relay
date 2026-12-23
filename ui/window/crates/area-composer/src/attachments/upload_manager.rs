// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/UploadManager.tsx

use super::upload_drop_modal::UploadDropModal;
use crate::dialogs::upload_alerts::{show_attachment_permission_denied, show_file_size_too_large, show_too_many_attachments};
use crate::hooks::use_slowmode::use_slowmode;
use crate::utils::clipboard_file_paste_utils::get_clipboard_data_files;
use base::constants::channel_constants::{message_states, message_types};
use base::wire::{self, Field, When};
use base::{time, Id};
use state::app::user_limits::get_max_attachments_per_message;
use state::component_bus as bus;
use state::messaging::message_commands::{self, SendMessageParams};
use state::messaging::upload::cloud_upload::MessageUploadMetadata;
use state::messaging::upload::file_upload_utils::count_oversized_attachments;
use state::messaging::upload::{cloud_upload, LocalFile};
use state::messaging::uploading_attachment::UploadingAttachment;
use state::{message_queue, users, Channel};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::state::modals;
use ui::utils::text_input_edit_utils::is_dialog_paste_target;
use view::prelude::*;
use wasm_bindgen::JsCast;

const UPLOAD_DROP_MODAL_KEY: &str = "upload-drop-modal";

fn has_file_transfer(event: &web_sys::DragEvent) -> bool {
    event.data_transfer().is_some_and(|data| data.types().includes(&"Files".into(), 0))
}

/// Another window than the one that shows where files may be dropped.
fn is_another_modal_open() -> bool {
    rx::untracked(|| modal_commands::has_modal_open() && !modals().has_modal(UPLOAD_DROP_MODAL_KEY))
}

/// A message of nothing but files, without asking for a text.
async fn send_at_once(channel_id: Id, files: Vec<LocalFile>) {
    let about: Vec<_> = files.iter().map(|file| (file.name.clone(), file.size, Some(file.kind.clone()))).collect();
    let pending = cloud_upload().create_and_start_uploads(channel_id, files).await;
    let nonce = Id::at(time::now());
    let Some(author) = rx::untracked(|| users().get_current_user()) else { return };
    let metadata = MessageUploadMetadata { content: Some(Str::default()), ..Default::default() };
    cloud_upload().claim_attachments_for_message(channel_id, nonce, Some(&pending), metadata);
    let Some(attachment) = UploadingAttachment::from_files(&about) else { return };
    let message = wire::Message {
        id: nonce,
        channel_id,
        author: Field::Is(author.to_wire()),
        r#type: Field::Is(message_types::DEFAULT),
        flags: Field::Is(0),
        pinned: Field::Is(false),
        mention_everyone: Field::Is(false),
        content: Field::Is(Str::default()),
        timestamp: Field::Is(When::from_ms(time::now())),
        mentions: Field::Is(vec![]),
        state: Field::Is(message_states::SENDING.into()),
        nonce: Field::Is(nonce.to_string().into()),
        attachments: Field::Is(vec![attachment]),
        ..Default::default()
    };
    message_commands::create_optimistic(channel_id, &message);
    let _ = message_commands::send(channel_id, SendMessageParams { nonce, has_attachments: true, ..Default::default() });
}

#[derive(Clone)]
struct Adding {
    channel_id: Id,
    can_attach_files: bool,
    can_send_messages: bool,
    is_slowmode_active: bool,
    /// Files that are being looked at and are not in the composer yet.
    pending: Ref<usize>,
}
impl Adding {
    async fn add(self, files: Vec<LocalFile>, direct_upload: bool) {
        let Self { channel_id, pending, .. } = self;
        if !self.can_send_messages {
            return;
        }
        if !self.can_attach_files {
            let has_only_images = !files.is_empty() && files.iter().all(|file| file.kind.starts_with("image/"));
            return show_attachment_permission_denied(has_only_images, true);
        }
        let max_attachments = rx::untracked(get_max_attachments_per_message) as usize;
        let direct_upload = direct_upload && !self.is_slowmode_active;
        let present = if direct_upload {
            0
        } else {
            rx::untracked(|| cloud_upload().get_textarea_attachments(channel_id).len()) + pending.get()
        };
        if present + files.len() > max_attachments {
            return show_too_many_attachments();
        }
        let oversized = count_oversized_attachments(&files).await;
        if oversized > 0 {
            return show_file_size_too_large(Some(oversized));
        }
        if direct_upload {
            return send_at_once(channel_id, files).await;
        }
        view::set_timeout(0, move || bus::FOCUS_TEXTAREA.dispatch(bus::FocusTextarea { channel: Some(channel_id), enter_keyboard_mode: false }));
        let count = files.len();
        pending.set(pending.get() + count);
        let attachments = cloud_upload().add_files(channel_id, files).await;
        message_queue().start_textarea_attachment_uploads(channel_id, &attachments);
        pending.set(pending.get().saturating_sub(count));
    }
}

/// Files that are dropped on the window or pasted into it.
#[component]
pub fn UploadManager(channel: Rc<Channel>, can_attach_files: bool, can_send_messages: bool) -> Node {
    let is_dragging = use_state(|| false);
    let drag_counter = use_state(|| 0u32);
    let is_shift_held = use_state(|| false);
    let was_dragging = use_ref(|| false);
    let pending = use_ref(|| 0usize);
    let is_slowmode_active = use_slowmode(&channel).is_active;
    let adding = Adding { channel_id: channel.id, can_attach_files, can_send_messages, is_slowmode_active, pending };
    let reset = move || {
        is_dragging.set(false);
        drag_counter.set(0);
        is_shift_held.set(false);
        modal_commands::pop_with_key(UPLOAD_DROP_MODAL_KEY);
    };
    // Whether files may go on over the window; the browser never opens them itself.
    let may_drag = move |event: &web_sys::DragEvent| {
        if !has_file_transfer(event) {
            return false;
        }
        event.prevent_default();
        if !can_send_messages {
            reset();
        }
        can_send_messages && can_attach_files
    };
    let on_enter = use_latest(move |event: web_sys::DragEvent| {
        if may_drag(&event) && !is_another_modal_open() {
            drag_counter.update(|count| *count += 1);
            is_dragging.set(true);
            is_shift_held.set(event.shift_key());
        }
    });
    let on_over = use_latest(move |event: web_sys::DragEvent| {
        if may_drag(&event) {
            is_shift_held.set(!is_slowmode_active && event.shift_key());
        }
    });
    let on_leave = use_latest(move |event: web_sys::DragEvent| {
        if may_drag(&event) && !is_another_modal_open() {
            drag_counter.update(|count| *count = count.saturating_sub(1));
        }
    });
    let on_drop = use_latest(with!((adding) move |event: web_sys::DragEvent| {
        if !has_file_transfer(&event) {
            return;
        }
        event.prevent_default();
        if !can_send_messages {
            return reset();
        }
        if is_another_modal_open() {
            return;
        }
        let direct_upload = !is_slowmode_active && event.shift_key();
        reset();
        let files = event.data_transfer().and_then(|data| data.files()).map(|files| LocalFile::list(&files)).unwrap_or_default();
        if !files.is_empty() {
            view::spawn(adding.clone().add(files, direct_upload));
        }
    }));
    let on_paste = use_latest(move |event: web_sys::ClipboardEvent| {
        let target = event.target().and_then(|target| target.dyn_into::<web_sys::Element>().ok());
        if event.default_prevented() || rx::untracked(modal_commands::has_modal_open) || target.is_some_and(|target| is_dialog_paste_target(&target)) {
            return;
        }
        let files = event.clipboard_data().map(|data| get_clipboard_data_files(&data)).unwrap_or_default();
        if !files.is_empty() {
            event.prevent_default();
            view::spawn(adding.clone().add(files, false));
        }
    });
    let on_key_down = use_latest(move |event: web_sys::KeyboardEvent| {
        if event.key() == "Escape" && is_dragging.get() {
            event.prevent_default();
            reset();
        }
    });
    use_effect((), move || {
        let window = dom::window();
        let drag = |name: &'static str, told: Callback<web_sys::DragEvent>| {
            Listener::new(&window, name, move |event: web_sys::DragEvent| told.call(event))
        };
        let listeners = [drag("dragenter", on_enter), drag("dragover", on_over), drag("dragleave", on_leave), drag("drop", on_drop)];
        let paste = Listener::new(&window, "paste", move |event: web_sys::ClipboardEvent| on_paste.call(event));
        let keys = Listener::new(&window, "keydown", move |event: web_sys::KeyboardEvent| on_key_down.call(event));
        Cleanup::new(move || drop((listeners, paste, keys)))
    });
    let (dragging, shift) = (is_dragging.get(), is_shift_held.get());
    use_effect((can_attach_files, can_send_messages, dragging), move || {
        if dragging && !(can_send_messages && can_attach_files) {
            reset();
        }
    });
    let count = drag_counter.get();
    use_effect(count, move || {
        if count == 0 {
            is_dragging.set(false);
        }
    });
    use_effect((dragging, channel.clone(), shift, is_slowmode_active), move || {
        if !dragging {
            if was_dragging.replace(false) {
                modal_commands::pop_with_key(UPLOAD_DROP_MODAL_KEY);
            }
            return;
        }
        was_dragging.set(true);
        let window = move || {
            jsx! { <UploadDropModal channel={channel.clone()} is_shift_held={shift} is_slowmode_active={is_slowmode_active} /> }
        };
        modal_commands::push_with_key(window, UPLOAD_DROP_MODAL_KEY);
    });
    use_effect((), || Cleanup::new(|| modal_commands::pop_with_key(UPLOAD_DROP_MODAL_KEY)));
    Node::Empty
}
