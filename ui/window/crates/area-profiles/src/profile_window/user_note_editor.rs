// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/user_profile_modal/UserNoteEditor.tsx

use base::{tr, Id};
use css::UserProfileModal as styles;
use state::streamer_mode;
use state::user::user_note_commands;
use ui::utils::auto_resizing_textarea::TextareaAutosize;
use ui::Trans;
use view::prelude::*;
use view::web::HtmlTextAreaElement;

fn put_cursor_at_end(textarea: &HtmlTextAreaElement) {
    let end = base::text::utf16_len(&textarea.value()) as u32;
    let _ = textarea.set_selection_range(end, end);
}

/// Saves when the field is left.
#[component]
pub fn UserNoteEditor(user_id: Id, initial_note: Str, auto_focus: bool, note_ref: Ref<Option<HtmlTextAreaElement>>) -> Node {
    let is_editing = use_state(|| false);
    let note = use_state(|| initial_note.clone());
    let last_synced = use_ref(|| (user_id, initial_note.clone()));
    let editing = is_editing.get();
    use_effect((initial_note.clone(), editing, user_id), move || {
        let known = last_synced.get();
        let next = (user_id, initial_note);
        if known != next {
            last_synced.set(next.clone());
            if known.0 != user_id || !editing {
                note.set(next.1);
            }
        }
    });
    use_effect(auto_focus, move || {
        let _ = note_ref.get().filter(|_| auto_focus)?;
        is_editing.set(true);
        Some(Frame::next(move |_| {
            if let Some(textarea) = note_ref.get() {
                let _ = textarea.focus();
                put_cursor_at_end(&textarea);
            }
        }))
    });
    let blur = move || {
        let written = note.get();
        if written != last_synced.get().1 {
            view::spawn(async move {
                let _ = user_note_commands::update(user_id, Some(&written)).await;
            });
        }
        is_editing.set(false);
    };
    let focus = move || {
        is_editing.set(true);
        if let Some(textarea) = note_ref.get() {
            put_cursor_at_end(&textarea);
        }
    };
    if streamer_mode().should_hide_personal_information() {
        return Node::Empty;
    }
    let look = if editing { styles::noteTextareaEditing } else { styles::noteTextareaNotEditing };
    jsx! {
        <div className={styles::userNoteEditor} data-flx="user.user-profile-modal.user-note-editor.div">
            <span className={styles::noteLabel} data-flx="user.user-profile-modal.user-note-editor.span"><Trans>"Note"</Trans></span>
            <TextareaAutosize ref={note_ref} aria-label={tr!("Note")} className={cx![styles::noteTextarea, styles::noteTextareaBase, look]}
                maxLength={256} maxRows={8.0} minRows={2.0} onBlur={blur} onChange={move |event: AnyEvent| note.set(event.value().into())}
                onFocus={focus} placeholder={(!editing).then(|| tr!("Click to add a note"))} value={note.get()}
                data-flx="user.user-profile-modal.user-note-editor.textarea-autosize.set-note" />
        </div>
    }
}
