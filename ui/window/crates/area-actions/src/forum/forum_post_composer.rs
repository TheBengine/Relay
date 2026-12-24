// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/components/ForumPostComposer.tsx

use super::forum_post_drafts::forum_post_drafts;
use super::forum_tag_picker::ForumComposerTags;
use crate::threads::use_thread_create_cooldown_seconds;
use base::constants::thread_constants::THREAD_NAME_MAX_LENGTH;
use base::{tr, Id, Str};
use css::{Forum as styles, Markup as markup_styles};
use icons::{EyeIcon, ImageSquareIcon, SmileyIcon, Weight, XIcon};
use markdown::{MarkdownContext, MarkdownOptions, SafeMarkdown};
use fluxer_markdown_parser::text::has_visible_content;
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::skin_tone_utils::get_skin_toned_surrogate;
use state::forum::forum_channel_utils::{is_media_channel, is_tag_required};
use state::forum::forum_commands::{create_forum_post, ForumPostInput};
use state::messaging::draft_commands::create_draft;
use state::messaging::message_submit_utils::claim_message_attachments;
use state::messaging::send_error::SendError;
use state::messaging::upload::cloud_upload::cloud_upload;
use state::slots::{self, ChannelTextareaControls, EmbeddedComposer, EmojiPick, OutgoingMessage};
use state::threads::thread_navigation::open_thread;
use state::{messaging_drafts, thread_panel, users, Channel};
use std::rc::Rc;
use ui::button::Button;
use ui::commands::toast_commands;
use ui::components::form::extract_error_message;
use ui_base::floating::Placement;
use ui_base::focus_ring::FocusRing;
use ui_base::popover::{Popout, PopoutRender};
use ui_base::theme::rem_from_px;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// Why this cannot be posted yet, if so.
fn refusal(forum: &Channel, outgoing: &OutgoingMessage, has_attachments: bool) -> Option<Str> {
    let draft = forum_post_drafts().get(forum.id).unwrap_or_default();
    if outgoing.favorite_meme_id.is_some() {
        return Some(tr!("Saved media cannot start a post. Upload the file instead."));
    }
    if draft.title.trim().is_empty() {
        return Some(tr!("Give the post a title before you send it."));
    }
    if is_tag_required(forum) && draft.tags.is_empty() {
        return Some(tr!("Pick at least one tag for this post."));
    }
    (is_media_channel(forum) && !has_attachments).then(|| tr!("Attach an image or a video to post in a media channel."))
}

fn error_detail(error: &SendError) -> Str {
    match error {
        SendError::Http(error) => extract_error_message(error),
        SendError::Other(detail) => detail.clone(),
        _ => Str::default(),
    }
}

fn send_post(forum: Rc<Channel>, draft_key: Str, outgoing: OutgoingMessage, has_attachments: bool, on_close: Callback) {
    let draft = forum_post_drafts().get(forum.id).unwrap_or_default();
    let nonce = Id::at(base::time::now());
    let content = outgoing.content;
    let has_attachments =
        has_attachments && !claim_message_attachments(draft_key.clone(), nonce, &content, None, None).is_empty();
    let input = ForumPostInput {
        name: draft.title.trim().to_owned().into(),
        applied_tags: draft.tags,
        content: content.clone(),
        nonce,
        has_attachments,
        sticker_ids: outgoing.stickers.iter().map(|sticker| sticker.id).collect(),
    };
    let account_key = users().view_account_key();
    view::spawn(async move {
        match create_forum_post(&forum, input).await {
            Ok(None) => {}
            Ok(Some(post)) => {
                thread_panel().start_create_cooldown(forum.id, f64::from(forum.rate_limit_per_user));
                on_close.run();
                open_thread(&post, None);
            }
            Err(error) => {
                let has_draft = rx::untracked(|| !messaging_drafts().get_draft(draft_key.clone()).is_empty());
                if !content.is_empty() && !has_draft {
                    create_draft(account_key.as_deref(), draft_key, &content, None);
                }
                toast_commands::brief_error(tr!("Couldn't create the post: {detail}", detail = error_detail(&error)));
            }
        }
    });
}

#[component]
fn PostPreview(forum: Rc<Channel>, body: Str) -> Node {
    let options = MarkdownOptions { channel_id: Some(forum.id), ..MarkdownOptions::of(MarkdownContext::StandardWithoutJumbo) };
    let shown = if has_visible_content(&body) {
        jsx! {
            <div className={markup_styles::markup} data-flx="forum.forum-post-composer.preview-markup">
                <SafeMarkdown content={body} options={options} />
            </div>
        }
    } else {
        jsx! { <span className={styles::hint} data-flx="forum.forum-post-composer.preview-empty">{tr!("Nothing to preview yet.")}</span> }
    };
    jsx! {
        <div className={styles::composerPreview} data-flx="forum.forum-post-composer.composer-preview">
            <span className={styles::composerPreviewLabel} data-flx="forum.forum-post-composer.composer-preview-label">{tr!("Preview")}</span>
            {shown}
        </div>
    }
}

#[component]
pub fn ForumPostComposer(forum: Rc<Channel>, on_close: Callback) -> Node {
    let forum_id = forum.id;
    let draft = forum_post_drafts().get(forum_id).unwrap_or_default();
    let error = use_state(|| None::<Str>);
    let body = use_state(Str::default);
    let preview = use_state(|| false);
    let controls = use_ref(|| None::<ChannelTextareaControls>);
    let title_input = use_ref(|| None::<HtmlElement>);
    let emoji_goes_to_body = use_ref(|| false);
    use_effect((), move || {
        if let Some(input) = title_input.get() {
            let _ = input.focus();
        }
    });
    let draft_key = Str::from(format!("forum-post:{forum_id}"));
    let is_media = is_media_channel(&forum);
    let has_files = !cloud_upload().get_textarea_attachments(draft_key.clone()).is_empty();
    let cooldown_seconds = use_thread_create_cooldown_seconds(&forum);
    let submit = Callback::new(with!((forum, draft_key, on_close) move |outgoing: OutgoingMessage| {
        rx::untracked(|| {
            let has_files = !cloud_upload().get_textarea_attachments(draft_key.clone()).is_empty();
            if let Some(why) = refusal(&forum, &outgoing, has_files) {
                error.set(Some(why));
                return false;
            }
            send_post(forum.clone(), draft_key.clone(), outgoing, has_files, on_close.clone());
            true
        })
    }));
    let is_ready = !draft.title.trim().is_empty()
        && cooldown_seconds == 0
        && (has_files || (!is_media && has_visible_content(&body.get())))
        && (!is_tag_required(&forum) || !draft.tags.is_empty());
    let insert_emoji = move |emoji: Rc<FlatEmoji>| {
        let input = title_input.get().and_then(|input| input.dyn_into::<web::HtmlInputElement>().ok());
        let Some(input) = input.filter(|_| !emoji_goes_to_body.get()) else {
            if let Some(controls) = controls.get() {
                controls.insert_emoji.call(emoji);
            }
            return;
        };
        let surrogate = get_skin_toned_surrogate(&emoji);
        let text = if surrogate.is_empty() { format!(":{}:", emoji.name) } else { surrogate.to_owned() };
        let value: Vec<u16> = input.value().encode_utf16().collect();
        let start = input.selection_start().ok().flatten().map_or(value.len(), |at| at as usize).min(value.len());
        let end = input.selection_end().ok().flatten().map_or(start, |at| at as usize).clamp(start, value.len());
        let added: Vec<u16> = text.encode_utf16().collect();
        let next = [&value[..start], &added, &value[end..]].concat();
        if next.len() > THREAD_NAME_MAX_LENGTH as usize {
            return;
        }
        view::flush_sync(|| {
            forum_post_drafts().update(forum_id, |draft| draft.title = String::from_utf16_lossy(&next).into());
            error.set(None);
        });
        let caret = (start + added.len()) as u32;
        let _ = input.set_selection_range(caret, caret);
    };
    let picker = move |popout: PopoutRender| {
        let on_select = Callback::new(move |(emoji, _): (Rc<FlatEmoji>, bool)| {
            insert_emoji(emoji);
            true
        });
        slots::EMOJI_PICKER.call(EmojiPick { on_select, on_close: popout.on_close, channel: Some(forum_id), as_reaction: false })
    };
    let placeholder = if is_media { tr!("Add a description (optional)") } else { tr!("Enter a message") };
    let composer = EmbeddedComposer {
        draft_key: draft_key.into(),
        on_submit: submit,
        placeholder,
        submit_on_enter: false,
        bare: true,
        controls: Some(controls),
        on_value_change: Some(Callback::new(move |text: Str| body.set(text))),
        on_focus: Some(Callback::new(move |()| emoji_goes_to_body.set(true))),
    };
    let type_title = move |event: AnyEvent| {
        forum_post_drafts().update(forum_id, |draft| draft.title = event.value().into());
        error.set(None);
    };
    let leave_title = move |event: KeyboardEvent| {
        if event.key() == "Enter" {
            event.prevent_default();
            if let Some(controls) = controls.get() {
                controls.focus.call(());
            }
        }
    };
    let pick_tags = move |tags: Vec<Id>| {
        forum_post_drafts().update(forum_id, |draft| draft.tags = tags);
        error.set(None);
    };
    let is_preview = preview.get();
    let attach = tr!("Add images or files");
    let add_emoji = tr!("Add emoji");
    let size = rem_from_px(20.0);
    jsx! {
        <div className={styles::composerCard} data-flx="forum.forum-post-composer.composer">
            <div className={styles::composerHead} data-flx="forum.forum-post-composer.composer-head">
                <input
                    className={styles::composerTitle}
                    value={draft.title.clone()}
                    onChange={type_title}
                    onFocus={move || emoji_goes_to_body.set(false)}
                    onKeyDown={leave_title}
                    placeholder={tr!("Give your post a title")}
                    aria-label={tr!("Post title")}
                    maxLength={THREAD_NAME_MAX_LENGTH}
                    ref={title_input}
                    autoComplete="off"
                    data-flx="forum.forum-post-composer.input.set-title"
                />
                <FocusRing offset={-2.0} data-flx="forum.forum-post-composer.focus-ring">
                    <button type="button" className={styles::composerIconButton} onClick={move || on_close.run()} aria-label={tr!("Discard post")}
                        data-flx="forum.forum-post-composer.icon-button.close">
                        <XIcon size={rem_from_px(18.0)} weight={Weight::Bold} data-flx="forum.forum-post-composer.x-icon" />
                    </button>
                </FocusRing>
            </div>
            <div className={cx![styles::composerBody, (is_preview, styles::composerBodyHidden)]} data-flx="forum.forum-post-composer.composer-body">
                {slots::EMBEDDED_COMPOSER.call((forum.clone(), cooldown_seconds > 0, composer))}
            </div>
            {is_preview.then(|| jsx! { <PostPreview forum={&forum} body={body.get()} /> })}
            {(cooldown_seconds > 0).then(|| jsx! {
                <div className={styles::hint} role="status" data-flx="forum.forum-post-composer.hint">
                    {tr!("You can start another thread in {seconds, plural, one {# second} other {# seconds}}.", seconds = cooldown_seconds)}
                </div>
            })}
            {error.get().map(|error| jsx! {
                <div className={styles::composerError} role="alert" data-flx="forum.forum-post-composer.error">{error}</div>
            })}
            <div className={styles::composerBar} data-flx="forum.forum-post-composer.composer-bar">
                <div className={styles::composerBarStart} data-flx="forum.forum-post-composer.composer-bar-start">
                    <Tooltip text={attach.clone()} data-flx="forum.forum-post-composer.attach-tooltip">
                        <FocusRing offset={-2.0} data-flx="forum.forum-post-composer.attach.focus-ring">
                            <button
                                type="button"
                                className={styles::composerIconButton}
                                onClick={move || {
                                    if let Some(controls) = controls.get() {
                                        controls.upload_files.call(());
                                    }
                                }}
                                aria-label={attach}
                                data-flx="forum.forum-post-composer.attach-button"
                            >
                                <ImageSquareIcon size={size.clone()} weight={Weight::Bold} data-flx="forum.forum-post-composer.image-icon" />
                            </button>
                        </FocusRing>
                    </Tooltip>
                    <Popout position={Placement::TOP_START} render={picker} tooltip={add_emoji.clone()}>
                        <FocusRing offset={-2.0} data-flx="forum.forum-post-composer.emoji.focus-ring">
                            <button type="button" className={styles::composerIconButton} aria-label={add_emoji}
                                data-flx="forum.forum-post-composer.emoji-button">
                                <SmileyIcon size={size.clone()} weight={Weight::Bold} data-flx="forum.forum-post-composer.smiley-icon" />
                            </button>
                        </FocusRing>
                    </Popout>
                    {(!forum.available_tags().is_empty()).then(|| jsx! {
                        <ForumComposerTags forum={&forum} selected={draft.tags.clone()} onChange={pick_tags} />
                    })}
                </div>
                <div className={styles::composerBarEnd} data-flx="forum.forum-post-composer.composer-bar-end">
                    <Tooltip text={if is_preview { tr!("Edit") } else { tr!("Preview") }} data-flx="forum.forum-post-composer.preview-tooltip">
                        <FocusRing offset={-2.0} data-flx="forum.forum-post-composer.preview.focus-ring">
                            <button
                                type="button"
                                className={cx![styles::composerIconButton, (is_preview, styles::composerIconButtonActive)]}
                                onClick={move || preview.set(!is_preview)}
                                aria-pressed={is_preview}
                                aria-label={tr!("Preview")}
                                data-flx="forum.forum-post-composer.preview-button"
                            >
                                <EyeIcon size={size} weight={Weight::Bold} data-flx="forum.forum-post-composer.eye-icon" />
                            </button>
                        </FocusRing>
                    </Tooltip>
                    <Button
                        small={true}
                        fitContent={true}
                        disabled={!is_ready}
                        onClick={move || {
                            if let Some(controls) = controls.get() {
                                controls.submit.call(());
                            }
                        }}
                        data-flx="forum.forum-post-composer.button.post"
                    >
                        {tr!("Post")}
                    </Button>
                </div>
            </div>
        </div>
    }
}
