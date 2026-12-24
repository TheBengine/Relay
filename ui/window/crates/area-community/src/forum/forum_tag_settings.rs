// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/components/settings/ForumTagSettings.tsx and ForumTagEditModal.tsx

use shared::forum_emoji::ForumEmoji;
use super::forum_tag_pill::{EmojiField, EmojiFieldNames};
use crate::channel::tabs::channel_overview_tab::settings_control_row::SettingsControlRow;
use crate::channel::tabs::channel_overview_tab::shared::ForumEmojiRef;
use base::constants::thread_constants::{FORUM_TAG_NAME_MAX_LENGTH, MAX_FORUM_TAGS_PER_CHANNEL};
use base::{texts, tr, Id};
use css::Forum as styles;
use host::http::Error;
use icons::{LockSimpleIcon, PencilSimpleIcon, PlusIcon, Weight};
use state::forum::forum_commands::{self, ForumTagInput};
use state::{channels, Channel};
use std::future::Future;
use std::rc::Rc;
use ui::commands::{modal_commands, toast_commands};
use ui::components::form::{extract_error_message, Input, Switch};
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant};
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Busy {
    Save,
    Delete,
}

#[component]
pub fn ForumTagEditModal(forum_id: Id, tag_id: Option<Id>) -> Node {
    let forum = channels().get_channel(forum_id);
    let existing = tag_id.and_then(|id| forum.as_ref()?.available_tags().iter().find(|tag| tag.id == id).cloned());
    let name = use_state(with!((existing) move || existing.map(|tag| tag.name).unwrap_or_default()));
    let is_moderated = use_state(with!((existing) move || existing.is_some_and(|tag| tag.moderated)));
    let emoji = use_state(with!((existing) move || {
        let tag = existing?;
        let emoji = ForumEmojiRef { emoji_id: tag.emoji_id.cloned(), emoji_name: tag.emoji_name.cloned() };
        (emoji != ForumEmojiRef::default()).then_some(emoji)
    }));
    let busy = use_state(|| None::<Busy>);
    let Some(forum) = forum.filter(|_| tag_id.is_none() || existing.is_some()) else { return Node::Empty };
    fn run(busy: State<Option<Busy>>, kind: Busy, action: impl Future<Output = Result<(), Error>> + 'static) {
        busy.set(Some(kind));
        view::spawn(async move {
            match action.await {
                Ok(()) => modal_commands::pop(),
                Err(error) => {
                    let detail = extract_error_message(&error);
                    toast_commands::brief_error(tr!("Couldn't save the tag: {detail}", detail = detail));
                }
            }
            busy.set(None);
        });
    }
    let trimmed = Str::from(name.get().trim().to_owned());
    let is_empty = trimmed.is_empty();
    let save = with!((forum) move || {
        let ForumEmojiRef { emoji_id, emoji_name } = emoji.get().unwrap_or_default();
        let (forum, tag) = (forum.clone(), ForumTagInput { id: None, name: trimmed.clone(), moderated: is_moderated.get(), emoji_id, emoji_name });
        run(busy, Busy::Save, async move {
            match tag_id {
                Some(id) => forum_commands::update_forum_tag(&forum, id, tag).await,
                None => forum_commands::create_forum_tag(&forum, tag).await,
            }
        });
    });
    let is_busy = busy.get().is_some();
    jsx! {
        <modal::Root size={ModalSize::Small} centered data-flx="forum.settings.forum-tag-edit-modal.modal-root">
            <modal::Header title={if tag_id.is_some() { tr!("Edit tag") } else { tr!("Create tag") }}
                data-flx="forum.settings.forum-tag-edit-modal.modal-header" />
            <modal::Content data-flx="forum.settings.forum-tag-edit-modal.modal-content">
                <div className={styles::settingsSection} data-flx="forum.settings.forum-tag-edit-modal.settings-section">
                    <Input value={name.get()} onChange={move |e: AnyEvent| name.set(e.value().into())} label={tr!("Tag name")}
                        maxLength={FORUM_TAG_NAME_MAX_LENGTH} autoFocus autoComplete="off"
                        data-flx="forum.settings.forum-tag-edit-modal.input.set-name" />
                    <span className={styles::fieldLabel} data-flx="forum.settings.forum-tag-edit-modal.settings-label">{tr!("Emoji")}</span>
                    <EmojiField value={emoji.get()} onChange={move |picked: Option<ForumEmojiRef>| emoji.set(picked)}
                        names={EmojiFieldNames {
                            row: "forum.settings.forum-tag-edit-modal.settings-row",
                            popout: "forum.settings.forum-tag-edit-modal.popout",
                            focus_ring: "forum.settings.forum-tag-edit-modal.focus-ring",
                            button: "forum.settings.forum-tag-edit-modal.emoji-picker-button",
                            smiley: "forum.settings.forum-tag-edit-modal.smiley-icon",
                            remove: "forum.settings.forum-tag-edit-modal.button.set-emoji",
                        }} />
                    <Switch label={tr!("Only moderators can use this tag")}
                        description={tr!("Members who can manage posts can add or remove it.")}
                        value={is_moderated.get()} onChange={move |on: bool| is_moderated.set(on)}
                        data-flx="forum.settings.forum-tag-edit-modal.switch.set-moderated" />
                </div>
            </modal::Content>
            <modal::Footer data-flx="forum.settings.forum-tag-edit-modal.modal-footer">
                {tag_id.map(|id| jsx! {
                    <Button variant={ButtonVariant::Danger} submitting={busy.get() == Some(Busy::Delete)} disabled={is_busy}
                        onClick={move || {
                            let forum = forum.clone();
                            run(busy, Busy::Delete, async move { forum_commands::delete_forum_tag(&forum, id).await });
                        }}
                        data-flx="forum.settings.forum-tag-edit-modal.button.run">
                        {tr!("Delete tag")}
                    </Button>
                })}
                <Button onClick={modal_commands::pop} variant={ButtonVariant::Secondary} data-flx="forum.settings.forum-tag-edit-modal.button.pop">
                    {texts::CANCEL}
                </Button>
                <Button onClick={save} submitting={busy.get() == Some(Busy::Save)} disabled={is_busy || is_empty}
                    data-flx="forum.settings.forum-tag-edit-modal.button.save">
                    {texts::SAVE}
                </Button>
            </modal::Footer>
        </modal::Root>
    }
}

fn open_tag_editor(forum_id: Id, tag_id: Option<Id>) {
    modal_commands::push(move || jsx! { <ForumTagEditModal forumId={forum_id} tagId={tag_id} /> });
}

#[component]
pub fn ForumTagSettings(forum: Rc<Channel>) -> Node {
    let forum_id = forum.id;
    let tags = forum.available_tags();
    let count = MAX_FORUM_TAGS_PER_CHANNEL;
    let tag_row = |tag: &base::wire::ForumTag| {
        let id = tag.id;
        jsx! {
            <div key={id} className={styles::tagListItem} data-flx="forum.settings.forum-tag-settings.tag-list-item">
                <span className={styles::tagListEmoji} data-flx="forum.settings.forum-tag-settings.tag-list-emoji">
                    <ForumEmoji id={tag.emoji_id.cloned()} name={tag.emoji_name.cloned()} />
                </span>
                <span className={styles::tagListName} data-flx="forum.settings.forum-tag-settings.tag-list-name">{&tag.name}</span>
                {tag.moderated.then(|| jsx! {
                    <LockSimpleIcon size={14} aria-label={tr!("Only moderators can use this tag")}
                        data-flx="forum.settings.forum-tag-settings.lock-simple-icon" />
                })}
                <FocusRing offset={-2.0} data-flx="forum.settings.forum-tag-settings.focus-ring">
                    <button type="button" className={styles::iconButton} onClick={move || open_tag_editor(forum_id, Some(id))}
                        aria-label={tr!("Edit tag")} data-flx="forum.settings.forum-tag-settings.icon-button.open-tag-editor">
                        <PencilSimpleIcon size={16} data-flx="forum.settings.forum-tag-settings.pencil-simple-icon" />
                    </button>
                </FocusRing>
            </div>
        }
    };
    jsx! {
        <SettingsControlRow label={tr!("Tags")} description={tr!("Tags help people find posts. You can add up to {count} tags.", count = count)}
            dataFlx="forum.settings.forum-tag-settings">
            {match tags.is_empty() {
                true => jsx! {
                    <span className={styles::hint} data-flx="forum.settings.forum-tag-settings.hint--2">{tr!("This forum has no tags yet.")}</span>
                },
                false => jsx! {
                    <div className={styles::tagList} data-flx="forum.settings.forum-tag-settings.tag-list">
                        {tags.iter().map(tag_row).collect::<Vec<_>>()}
                    </div>
                },
            }}
            <div className={styles::settingsRow} data-flx="forum.settings.forum-tag-settings.settings-row">
                <Button small variant={ButtonVariant::Secondary} disabled={tags.len() >= count as usize}
                    leftIcon={jsx! { <PlusIcon size={16} weight={Weight::Bold} data-flx="forum.settings.forum-tag-settings.plus-icon" /> }}
                    onClick={move || open_tag_editor(forum_id, None)} data-flx="forum.settings.forum-tag-settings.button.open-tag-editor">
                    {tr!("Add tag")}
                </Button>
            </div>
        </SettingsControlRow>
    }
}
