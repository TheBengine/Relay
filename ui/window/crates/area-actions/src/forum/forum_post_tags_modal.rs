// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/components/ForumPostTagsModal.tsx

use super::forum_tag_picker::ForumTagPicker;
use super::report_forum_error;
use base::{texts, tr, Id};
use state::channels;
use state::forum::forum_channel_utils::get_post_forum;
use state::forum::forum_commands::set_post_tags;
use ui::button::{Button, ButtonVariant};
use ui::commands::modal_commands;
use ui::components::form::extract_error_message;
use ui::dialogs::{modal, ModalSize};
use view::prelude::*;

#[component]
pub fn ForumPostTagsModal(post_id: Id) -> Node {
    let post = channels().get_channel(post_id);
    let forum = post.as_ref().and_then(|post| get_post_forum(post));
    let selected = use_state(|| post.as_ref().map(|post| post.applied_tags().to_vec()).unwrap_or_default());
    let submitting = use_state(|| false);
    let is_missing = forum.is_none();
    use_effect(is_missing, move || {
        if is_missing {
            modal_commands::pop();
        }
    });
    let (Some(post), Some(forum)) = (post, forum) else { return Node::Empty };
    let save = move || {
        let post = post.clone();
        let tags = rx::untracked(|| selected.get());
        submitting.set(true);
        view::spawn(async move {
            match set_post_tags(&post, &tags).await {
                Ok(()) => modal_commands::pop(),
                Err(error) => report_forum_error(extract_error_message(&error)),
            }
            submitting.set(false);
        });
    };
    jsx! {
        <modal::Root size={ModalSize::Small} centered={true} data-flx="forum.forum-post-tags-modal.modal-root">
            <modal::Header title={tr!("Edit tags")} data-flx="forum.forum-post-tags-modal.modal-header" />
            <modal::Content data-flx="forum.forum-post-tags-modal.modal-content">
                <ForumTagPicker forum={forum} selected={selected.get()} onChange={move |next: Vec<Id>| selected.set(next)} />
            </modal::Content>
            <modal::Footer data-flx="forum.forum-post-tags-modal.modal-footer">
                <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary} data-flx="forum.forum-post-tags-modal.button.pop">
                    {tr!(texts::CANCEL)}
                </Button>
                <Button onClick={save} submitting={submitting.get()} data-flx="forum.forum-post-tags-modal.button.save">
                    {tr!(texts::SAVE)}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}
