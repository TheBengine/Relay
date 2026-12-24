// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/components/ThreadCreatePane.tsx, without private threads, which Relay has not

use super::thread_sign;
use super::thread_starter_send::{send_thread_starter, use_thread_create_cooldown_seconds, ThreadStarter};
use base::constants::thread_constants::THREAD_NAME_MAX_LENGTH;
use base::rules::threads::public_thread_type_for;
use base::text::utf16_truncate;
use base::{tr, Id};
use css::ThreadCreatePane as styles;
use markdown::text::plaintext::{parse_and_render_to_plaintext, PlaintextOptions};
use markdown_ast::{flags_for, MarkdownContext};
use state::messaging::draft_commands::create_draft;
use state::messaging::message_submit_utils::claim_message_attachments;
use state::messaging::upload::cloud_upload::cloud_upload;
use state::messaging::uploading_attachment::UploadingAttachment;
use state::slots::{self, EmbeddedComposer, MessagePreview, OutgoingMessage};
use state::threads::thread_action_rules::{can_create_thread_in, ThreadCreateKind};
use state::threads::thread_commands::{create_thread, create_thread_from_message};
use state::threads::thread_navigation::open_thread;
use state::{messaging_drafts, messaging_messages, thread_panel, users, Channel, Message};
use std::rc::Rc;
use ui::commands::toast_commands;
use ui::components::form::{extract_error_message, Input};
use view::prelude::*;

/// The message in one line, as long as a name may be.
fn suggested_name(parent: &Channel, message: &Message) -> Str {
    let options = PlaintextOptions {
        channel_id: Some(parent.id),
        include_emoji_names: true,
        mention_channels: Some(message.mention_channels.clone()),
        ..Default::default()
    };
    let text = parse_and_render_to_plaintext(&message.content, flags_for(MarkdownContext::StandardWithoutJumbo), &options);
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    utf16_truncate(&text, THREAD_NAME_MAX_LENGTH as usize).to_owned().into()
}

/// Gives a field the focus, as soon as nothing around it is `inert` any more.
pub fn use_focus_when_reachable(input: Ref<Option<HtmlElement>>) {
    use_effect((), move || {
        let input = input.get()?;
        let Some(inert) = input.closest("[inert]").ok().flatten() else {
            let _ = input.focus();
            return None;
        };
        let done = std::cell::Cell::new(false);
        let heard = wasm_bindgen::closure::Closure::<dyn Fn()>::new(move || {
            if !done.get() && !matches!(input.closest("[inert]"), Ok(Some(_))) {
                done.set(true);
                let _ = input.focus();
            }
        });
        let observer = web::MutationObserver::new(heard.as_ref().unchecked_ref()).ok()?;
        let options = web::MutationObserverInit::new();
        options.set_attributes(true);
        options.set_attribute_filter(&js_sys::Array::of1(&JsValue::from_str("inert")));
        let _ = observer.observe_with_options(&inert, &options);
        Some(move || {
            observer.disconnect();
            drop(heard);
        })
    });
}

#[component]
pub fn ThreadCreatePane(parent: Rc<Channel>, message_id: Option<Id>) -> Node {
    let name = use_state(String::new);
    let name_error = use_state(|| None::<Str>);
    let name_input = use_ref(|| None::<HtmlElement>);
    use_focus_when_reachable(name_input);
    let source_message = message_id.and_then(|id| messaging_messages().get_message(parent.id, id));
    let suggested = source_message.as_ref().map(|message| suggested_name(&parent, message)).unwrap_or_default();
    let draft_key = Str::from(format!("thread-create:{}", parent.id));
    let kind = if message_id.is_some() { ThreadCreateKind::FromMessage } else { ThreadCreateKind::Public };
    let cooldown_seconds = use_thread_create_cooldown_seconds(&parent);
    let disabled = cooldown_seconds > 0 || !can_create_thread_in(&parent, kind);

    let submit = Callback::new(with!((parent, suggested, draft_key) move |outgoing: OutgoingMessage| {
        let typed = rx::untracked(|| name.get());
        let chosen = Some(typed.trim()).filter(|typed| !typed.is_empty()).unwrap_or(&suggested);
        let chosen = utf16_truncate(chosen, THREAD_NAME_MAX_LENGTH as usize).to_owned();
        if chosen.is_empty() {
            name_error.set(Some(tr!("Give the thread a name before you send.")));
            return false;
        }
        let nonce = Id::at(base::time::now());
        let claimed = claim_message_attachments(draft_key.clone(), nonce, &outgoing.content, None, None);
        let files: Vec<_> = claimed.iter().map(|file| (file.filename.clone(), file.file.size, None)).collect();
        let starter = ThreadStarter {
            content: outgoing.content,
            attachments: UploadingAttachment::from_files(&files).into_iter().collect(),
            has_attachments: outgoing.has_attachments,
            stickers: outgoing.stickers,
            favorite_meme_id: outgoing.favorite_meme_id,
        };
        let (parent, draft_key) = (parent.clone(), draft_key.clone());
        let account_key = rx::untracked(|| users().view_account_key());
        view::spawn(async move {
            let made = match message_id {
                Some(message_id) => create_thread_from_message(&parent, message_id, &chosen, None).await,
                None => create_thread(&parent, &chosen, public_thread_type_for(parent.kind), None, None).await,
            };
            match made {
                Ok(None) => {}
                Ok(Some(thread)) => {
                    thread_panel().start_create_cooldown(parent.id, f64::from(parent.rate_limit_per_user));
                    name.set(String::new());
                    let has_something = !starter.content.trim().is_empty()
                        || !starter.attachments.is_empty()
                        || !starter.stickers.is_empty()
                        || starter.favorite_meme_id.is_some();
                    if has_something {
                        send_thread_starter(&thread, nonce, starter);
                    }
                    open_thread(&thread, None);
                }
                Err(error) => {
                    let has_draft = rx::untracked(|| !messaging_drafts().get_draft(&draft_key.clone().into()).is_empty());
                    if !starter.content.is_empty() && !has_draft {
                        create_draft(account_key.as_deref(), draft_key, &starter.content, None);
                    }
                    cloud_upload().restore_attachments_to_textarea(nonce);
                    let detail = extract_error_message(&error);
                    toast_commands::brief_error(tr!("Could not start the thread: {detail}", detail = detail));
                }
            }
        });
        true
    }));
    let placeholder = if suggested.is_empty() { tr!("New thread") } else { suggested };
    let composer = EmbeddedComposer {
        draft_key: draft_key.into(),
        on_submit: submit,
        placeholder: tr!("Enter a message to start the conversation!"),
        submit_on_enter: true,
        bare: false,
        controls: None,
        on_value_change: None,
        on_focus: None,
    };
    jsx! {
        <div className={styles::pane} data-flx="threads.thread-create-pane.pane">
            <div className={styles::body} data-flx="threads.thread-create-pane.body">
                <div className={styles::icon} aria-hidden={true} data-flx="threads.thread-create-pane.icon">
                    {thread_sign(styles::iconGlyph, "threads.thread-create-pane.icon-glyph")}
                </div>
                <Input
                    ref={name_input}
                    value={name.get()}
                    onChange={move |event: AnyEvent| {
                        name.set(event.value());
                        name_error.set(None);
                    }}
                    label={tr!("Thread name")}
                    placeholder={placeholder}
                    maxLength={THREAD_NAME_MAX_LENGTH}
                    autoComplete="off"
                    error={name_error.get()}
                    data-flx="threads.thread-create-pane.input.name"
                />
                {source_message.map(|message| jsx! {
                    <div className={styles::sourcePreview} data-flx="threads.thread-create-pane.source-preview">
                        {slots::MESSAGE_PREVIEW.call(MessagePreview { message, channel: parent.clone(), place: Default::default() })}
                    </div>
                })}
            </div>
            {(cooldown_seconds > 0).then(|| jsx! {
                <div className={styles::cooldown} role="status" data-flx="threads.thread-create-pane.cooldown">
                    {tr!("You can start another thread in {seconds, plural, one {# second} other {# seconds}}.", seconds = cooldown_seconds)}
                </div>
            })}
            {slots::EMBEDDED_COMPOSER.call((parent, disabled, composer))}
        </div>
    }
}
