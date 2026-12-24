// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/LexicalChannelTextareaContent.tsx

use super::channel_textarea_parts::{action_row, placeholder_text, section, slot_resolvers, ChannelTextareaControls, EmbeddedComposer};
use super::channel_reply_bar::ReplyBar;
use crate::attachments::channel_attachment_area::ChannelAttachmentArea;
use super::channel_stickers_area::ChannelStickersArea;
use super::composer_status_rail::ComposerStatusRail;
use super::message_character_counter::MessageCharacterCounter;
use super::slash_command_param_bar::SlashCommandParamBar;
use crate::hooks::use_channel_composer_draft_focus_restore::use_channel_composer_draft_focus_restore;
use crate::hooks::use_channel_composer_global_shortcuts::use_channel_composer_global_shortcuts;
use crate::hooks::use_channel_composer_paste::{use_channel_composer_paste, ChannelComposerPaste};
use crate::hooks::use_composer_boundary::use_composer_boundary;
use crate::hooks::use_composer_files::use_composer_files;
use crate::hooks::use_composer_focus::{use_composer_focus, ComposerFocus};
use crate::hooks::use_composer_show_all_buttons::use_composer_show_all_buttons;
use crate::hooks::use_markdown_keybinds::use_markdown_keybinds;
use crate::hooks::use_mention_confirmation::use_mention_confirmation;
use crate::hooks::use_message_submission::{use_message_submission, MessageSubmission, OutgoingMessage};
use crate::hooks::use_slowmode::use_slowmode;
use crate::hooks::use_textarea_draft_and_typing::{use_textarea_draft_and_typing, TextareaDraftAndTyping};
use crate::hooks::use_textarea_expression_handlers::{use_textarea_expression_handlers, ExpressionTarget};
use crate::hooks::use_textarea_expression_picker::{use_textarea_expression_picker, TextareaExpressionPickerOptions};
use crate::hooks::use_textarea_submit::{should_block_submission_for_slowmode, use_textarea_submit, TextareaSubmit};
use crate::lexical::composer_pills::WithComposerPills;
use crate::lexical::use_lexical_autocomplete::{use_lexical_autocomplete, LexicalAutocomplete};
use crate::textarea::textarea_buttons::{ShownButtons, TextareaButtons};
use crate::textarea::textarea_plus_button::TextareaPlusButton;
use crate::textarea::textarea_plus_menu::TextareaPlusMenu;
use crate::utils::attachment_permission_utils::{can_attach_files_in_channel, may_attach_files};
use crate::utils::lexical_message_command::{resolve_lexical_message_command, LexicalMessageCommandResolution};
use crate::utils::reaction_shorthand_utils::get_reaction_shortcode_name;
use crate::utils::replace_command_utils::is_replace_command;
use crate::utils::typed_emoji_shortcode_utils::{
    create_composer_emoji_payload, resolve_typed_emoji_shortcodes, resolve_typed_emoji_token,
};
use crate::dialogs::create_poll_modal::{can_create_polls, CreatePollModal};
use css::InputWrapper as wrapper_styles;
use css::LexicalChannelTextareaContent as lexical_styles;
use css::TextareaInput as styles;
use editor::composer::autocomplete_trigger_policy::TriggerType;
use editor::composer::composer_handle::ComposerHandle;
use editor::composer::composer_insertion::{insert_composer_emoji, ComposerReplacementLimit};
use editor::composer::composer_serialization::ComposerProjection;
use editor::composer::lexical_composer_input::LexicalComposerInput;
use editor::composer::slash_slot_focus::SlashCommandComposerState;
use editor::composer::textarea_segment_manager::TextareaSegmentManager;
use editor::core::wide::Wide;
use shared::controls::FLX;
use state::app::user_limits::{get_max_attachments_per_message, get_max_message_length};
use state::boot_state::{register_frame_composer, FrameComposer};
use state::channel::channel_sticker_commands::remove_pending_sticker;
use state::component_bus as bus;
use state::emoji::emoji_types::FlatEmoji;
use state::messaging::composer_key::ComposerKey;
use state::messaging::message_request_utils::{
    can_submit_composer_content, get_composer_message_content, has_visible_message_content, ComposerSubmitSignals,
};
use state::messaging::upload::cloud_upload::cloud_upload;
use state::messaging::{draft_commands, message_commands};
use state::threads::active_composer::active_composer;
use state::threads::thread_action_rules::can_start_thread_in;
use state::{
    channel_sticker, chat_input_settings, expression_picker, message_edit, message_reply, messaging_drafts,
    messaging_messages, runtime_config, slots, Channel,
};
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::commands::context_menu_commands;
use ui_base::accessibility::accessibility;
use ui_base::state::{keyboard_mode, popouts};
use view::prelude::*;

const NON_COMMAND_TRIGGERS: &[TriggerType] = &[
    TriggerType::Mention,
    TriggerType::Channel,
    TriggerType::Emoji,
    TriggerType::Meme,
    TriggerType::Gif,
    TriggerType::Sticker,
];

#[component]
pub fn LexicalChannelTextareaContent(
    account_key: Option<Str>,
    channel: Rc<Channel>,
    disabled: bool,
    input_suppressed: bool,
    embedded: Option<EmbeddedComposer>,
) -> Node {
    let channel_id = channel.id;
    let is_channel = embedded.is_none();
    let bare = embedded.as_ref().is_some_and(|embedded| embedded.bare);
    let composer_key = embedded.as_ref().map_or_else(|| channel_id.into(), |embedded| embedded.draft_key.clone());
    let input_disabled = disabled || input_suppressed;
    let draft = messaging_drafts().get_draft(&composer_key);
    let draft_segments = messaging_drafts().get_draft_segments(&composer_key);
    let initial = use_memo((), || {
        if disabled || draft.is_empty() { (Wide::default(), Vec::new()) } else { (Wide::from(&*draft), draft_segments.to_vec()) }
    });
    let value = use_state(|| initial.0.clone());
    let segment_manager = use_ref(|| {
        let mut manager = TextareaSegmentManager::default();
        manager.set_segments(initial.1.clone());
        manager
    });
    let previous_value = use_ref(|| initial.0.clone());
    let editor_display = use_ref(|| initial.0.clone());
    let wire_value = use_state(|| segment_manager.with(|manager| manager.display_to_actual(&initial.0)));
    let slash_command = use_state(SlashCommandComposerState::default);
    let is_focused = use_state(|| false);
    let handle = use_ref(|| None::<ComposerHandle>);
    let container = use_ref(|| None::<HtmlElement>);
    let editable = use_ref(|| None::<HtmlElement>);
    let content_area = use_ref(|| None::<HtmlElement>);
    let reply_description_id = use_id();
    let show_all_buttons = use_composer_show_all_buttons(container);
    use_markdown_keybinds(is_focused.get() && !input_disabled, true);

    let editing_message_id = if is_channel { message_edit().get_editing_message_id(channel_id) } else { None };
    let replying = if is_channel { message_reply().get_replying_message(channel_id) } else { None };
    let referenced_message = if is_channel { message_reply().get_referenced_message(channel_id) } else { None };
    let attachments = cloud_upload().get_textarea_attachments(&composer_key);
    let has_attachments = !attachments.is_empty();
    let has_pending_sticker = channel_sticker().get_pending_sticker(channel_id).is_some();
    let max_message_length = get_max_message_length() as i32;
    let max_attachments = get_max_attachments_per_message() as usize;
    let slowmode = use_slowmode(&channel);

    use_effect((), move || {
        let found = container.get().and_then(|container| container.query_selector("[data-channel-textarea]").ok().flatten());
        editable.set(found.and_then(|found| wasm_bindgen::JsCast::dyn_into(found).ok()));
        // It rests in memory for a while after this is gone, and would keep the whole page with it.
        move || editable.set(None)
    });
    use_composer_focus(ComposerFocus {
        composer_key: composer_key.clone(),
        handle,
        container,
        content_area,
        editable,
        is_focused,
        input_disabled,
        input_suppressed,
        editing_message_id,
    });
    use_channel_composer_draft_focus_restore(
        handle,
        editable,
        !initial.0.is_empty(),
        !input_disabled && editing_message_id.is_none(),
    );
    // What was written on the picture of the last screen, before this window was there.
    use_layout_effect((account_key.clone(), composer_key.clone()), with!((account_key, composer_key) move || {
        let registration = register_frame_composer(FrameComposer {
            handle: Rc::new(move || handle.get()),
            adopt: Rc::new(move |text| {
                draft_commands::create_draft(account_key.as_deref(), &composer_key, text, None);
            }),
        });
        move || drop(registration)
    }));
    let fetches_slowmode = channel.guild_id.is_some() && channel.rate_limit_per_user > 0;
    use_effect(fetches_slowmode, move || {
        if fetches_slowmode {
            view::spawn(async move {
                state::channel::channel_commands::fetch_slowmode_state(channel_id).await;
            });
        }
    });

    // What is put into the field from outside; what the field itself says is in `editor_display` already.
    use_layout_effect(value.get(), move || {
        let next = rx::untracked(|| value.get());
        if next != editor_display.get() {
            editor_display.set(next.clone());
            if let Some(handle) = handle.get() {
                handle.hydrate(next, segment_manager.with(TextareaSegmentManager::segments_copy));
            }
        }
    });
    let on_change = use_latest(move |ComposerProjection { display, segments, wire }: ComposerProjection| {
        editor_display.set(display.clone());
        segment_manager.update(|manager| manager.set_segments(segments));
        previous_value.set(display.clone());
        rx::batch(|| {
            value.set(display);
            wire_value.set(wire);
        });
    });
    let empty_the_field = move || {
        if let Some(handle) = handle.get() {
            handle.clear();
        }
        value.set(Wide::default());
        segment_manager.update(TextareaSegmentManager::clear);
    };
    let focus = move || {
        if let Some(handle) = handle.get() {
            handle.focus();
        }
    };
    let clear_field_and_draft = use_latest(with!((account_key, composer_key) move |(): ()| {
        empty_the_field();
        draft_commands::delete_draft(account_key.as_deref(), &composer_key);
        focus();
    }));

    let send_message = use_message_submission(MessageSubmission {
        account_key: account_key.clone(),
        channel: channel.clone(),
        referenced_message: referenced_message.clone(),
        reply_mentioning: replying.as_ref().map(|reply| reply.mentioning),
    });
    let send_poll = send_message.clone();
    let submit_with = embedded.as_ref().map_or(send_message, |embedded| embedded.on_submit.clone());
    let send = use_latest(with!((submit_with) move |outgoing: OutgoingMessage| {
        let was_sent = submit_with.call(outgoing);
        if was_sent {
            empty_the_field();
        }
        was_sent
    }));
    let wire = wire_value.get();
    let on_mention_confirmation_needed =
        use_mention_confirmation(channel_id, container, editable, handle, wire.trim().text().into(), send.clone());

    let trimmed = use_memo((wire.trim(), channel.clone()), || {
        Str::from(resolve_typed_emoji_shortcodes(&wire.trim(), Some(&channel), None).text())
    });
    let content = get_composer_message_content(&trimmed);
    let content_length = Wide::from(&*content).len();
    let has_message_content = has_visible_message_content(&content);
    let is_blocked_by_slowmode = slowmode.is_active && {
        let command =
            if is_channel { resolve_lexical_message_command(handle.get().as_ref()) } else { LexicalMessageCommandResolution::NoCommand };
        should_block_submission_for_slowmode(true, &command, is_channel && is_replace_command(&wire.text()))
    };
    let is_over_limit = content_length > max_message_length;

    use_channel_composer_paste(ChannelComposerPaste {
        channel: channel.clone(),
        attachment_key: composer_key.clone(),
        handle,
        editable,
        is_focused: is_focused.get(),
        max_message_length,
        max_attachments,
        attachment_count: attachments.len(),
        input_disabled,
    });
    let (upload_files, upload_as_file) = use_composer_files(
        channel.clone(),
        composer_key.clone(),
        attachments.len(),
        input_disabled,
        Callback::new(move |(): ()| focus()),
    );
    let upload_as_file = use_latest(with!((clear_field_and_draft) move |(): ()| {
        upload_as_file.call((rx::untracked(|| value.get()).text().into(), clear_field_and_draft.clone()));
    }));
    use_textarea_expression_handlers(
        ExpressionTarget { value, previous_value, segment_manager, key: composer_key.clone(), enabled: !input_disabled },
        submit_with,
    );
    let insert_emoji = use_callback((), move |picked: Rc<FlatEmoji>| {
        let name = get_reaction_shortcode_name(&picked);
        handle.get().is_some_and(|handle| {
            insert_composer_emoji(&handle, create_composer_emoji_payload(&picked), Some(&name), &ComposerReplacementLimit::default())
        })
    });
    let on_emoji_select = use_callback((), with!((insert_emoji) move |(picked, keeps_open): (Rc<FlatEmoji>, bool)| {
        let was_inserted = insert_emoji.call(picked);
        if was_inserted && !keeps_open {
            expression_picker().close();
            popouts().request_close(&format!("expression-picker-{channel_id}").into());
        }
        was_inserted
    }));
    let (trigger, invisible_trigger) = (use_ref(|| None::<HtmlElement>), use_ref(|| None::<HtmlElement>));
    let (is_picker_open, on_picker_toggle) = use_textarea_expression_picker(TextareaExpressionPickerOptions {
        channel_id,
        on_emoji_select,
        trigger,
        invisible_trigger,
        textarea: editable.into(),
        enabled: !input_disabled,
    });
    use_composer_boundary(channel_id, has_attachments, has_pending_sticker);

    let can_submit = can_submit_composer_content(ComposerSubmitSignals {
        input_disabled,
        is_submission_blocked_by_slowmode: is_blocked_by_slowmode,
        is_over_character_limit: is_over_limit,
        has_message_content,
        has_attachments,
        has_pending_sticker,
    });
    let submit = use_textarea_submit(TextareaSubmit {
        draft_owner: account_key.clone(),
        channel_id,
        guild_id: channel.guild_id,
        draft_key: composer_key.clone(),
        commands_enabled: is_channel,
        value,
        segment_manager,
        handle,
        is_slowmode_active: slowmode.is_active,
        attachment_count: attachments.len(),
        has_pending_sticker,
        send,
        on_mention_confirmation_needed,
    });
    let on_submit = use_latest(with!((channel) move |(): ()| {
        if can_submit && (!has_attachments || may_attach_files(&channel)) {
            submit.call(());
        }
    }));

    // Escape takes away one thing at a time.
    let dismiss_topmost = use_latest(with!((composer_key, clear_field_and_draft, replying) move |(): ()| {
        if editing_message_id.is_some() {
            message_commands::stop_edit(channel_id);
        } else if has_pending_sticker {
            remove_pending_sticker(channel_id);
            focus();
        } else if has_attachments {
            cloud_upload().clear_textarea(&composer_key, false);
            focus();
        } else if resolve_lexical_message_command(handle.get().as_ref()) != LexicalMessageCommandResolution::NoCommand {
            clear_field_and_draft.call(());
        } else if replying.is_some() {
            message_commands::stop_reply(channel_id);
            focus();
        } else {
            return false;
        }
        true
    }));
    use_effect((), move || {
        bus::TEXTAREA_DISMISS_AFFORDANCE.subscribe(move |channel| channel == channel_id && dismiss_topmost.call(()))
    });
    let on_key_down = move |event: KeyboardEvent| {
        if event.default_prevented() || event.is_composing() || event.key() != "Escape" || event.shift_key() {
            return;
        }
        if bus::TEXTAREA_DISMISS_AFFORDANCE.dispatch_to_first_result(channel_id, |closed| *closed).is_some() {
            event.prevent_default();
            event.stop_propagation();
        } else {
            keyboard_mode().exit();
        }
    };
    let on_arrow_up = use_callback(is_channel, move |(): ()| {
        rx::untracked(|| {
            if keyboard_mode().enabled() {
                bus::FOCUS_BOTTOMMOST_MESSAGE.dispatch(channel_id);
                return true;
            }
            let last = messaging_messages().get_last_editable_message(channel_id).filter(|_| is_channel);
            last.map(|message| message_commands::start_edit(channel_id, message.id, &message.content)).is_some()
        })
    });
    use_textarea_draft_and_typing(TextareaDraftAndTyping {
        draft_owner: account_key.clone(),
        draft_key: composer_key.clone(),
        typing_channel_id: is_channel.then_some(channel_id),
        value,
        draft: Some(draft),
        draft_segments,
        previous_value,
        segment_manager,
        enabled: !disabled,
        typing_enabled: !input_disabled,
    });
    use_channel_composer_global_shortcuts(
        channel_id,
        handle,
        editable,
        input_disabled,
        is_focused.get(),
        Callback::new(with!((on_arrow_up) move |(): ()| {
            on_arrow_up.call(());
        })),
    );
    use_effect((), with!((embedded, insert_emoji, upload_files, on_submit) move || {
        let controls = embedded.and_then(|embedded| embedded.controls)?;
        controls.set(Some(ChannelTextareaControls {
            submit: on_submit,
            insert_emoji: Callback::new(move |picked| {
                insert_emoji.call(picked);
            }),
            upload_files,
            focus: Callback::new(move |(): ()| focus()),
        }));
        Some(move || controls.set(None))
    }));
    use_effect(value.get(), with!((embedded) move || {
        if let Some(on_value_change) = embedded.and_then(|embedded| embedded.on_value_change) {
            on_value_change.call(rx::untracked(|| value.get()).text().into());
        }
    }));
    let on_send_voice_message = use_callback(channel_id, move |(): ()| {
        context_menu_commands::close();
        slots::OPEN_VOICE_MESSAGE_COMPOSER.call(channel_id);
    });
    use_effect((composer_key.clone(), input_disabled), with!((composer_key, upload_files) move || {
        let is_meant = with!((composer_key) move |channel: base::Id| composer_key == ComposerKey::from(channel));
        let uploads = bus::TEXTAREA_UPLOAD_FILE.subscribe(with!((is_meant) move |channel| {
            if !input_disabled && is_meant(channel) {
                upload_files.call(());
            }
        }));
        let voice = bus::TEXTAREA_SEND_VOICE_MESSAGE.subscribe(move |channel| {
            is_meant(channel).then(|| {
                if !input_disabled {
                    slots::OPEN_VOICE_MESSAGE_COMPOSER.call(channel_id);
                }
                !input_disabled
            })
        });
        move || drop((uploads, voice))
    }));

    let slash = slash_command.get();
    let menu = with!((channel, upload_files, send_poll) move || {
        let on_create_thread = (is_channel && can_start_thread_in(&channel)).then(|| {
            Callback::new(with!((channel) move |(): ()| {
                context_menu_commands::close();
                slots::OPEN_CREATE_THREAD.call((channel.clone(), None));
            }))
        });
        let on_create_poll = (is_channel && can_create_polls(&channel)).then(|| {
            Callback::new(with!((send_poll) move |(): ()| {
                context_menu_commands::close();
                if !input_disabled {
                    let send_poll = send_poll.clone();
                    modal_commands::push(move || jsx! { <CreatePollModal on_submit={send_poll.clone()} /> });
                }
            }))
        });
        jsx! {
            <TextareaPlusMenu
                on_upload_file={upload_files.clone()}
                can_attach_files={can_attach_files_in_channel(&channel)}
                can_send_messages={!input_disabled}
                has_text_content={!rx::untracked(|| value.get()).trim().is_empty()}
                on_upload_as_file={upload_as_file.clone()}
                on_send_voice_message={is_channel.then(|| on_send_voice_message.clone())}
                on_create_thread={on_create_thread}
                on_create_poll={on_create_poll}
            />
        }
    });
    let autocomplete = use_lexical_autocomplete(LexicalAutocomplete {
        channel: Some(channel.clone()),
        handle,
        reference: container.into(),
        enabled: !input_disabled,
        allowed_triggers: (!is_channel).then_some(NON_COMMAND_TRIGGERS),
        allow_media_options: true,
        allow_special_mentions: true,
        max_actual_length: None,
        on_exceed_max_length: None,
    });
    let is_autocomplete_visible = !input_disabled && autocomplete.is_attached;
    let shown = ShownButtons {
        gif: accessibility().show_gif_button() && runtime_config().gif_enabled(),
        memes: accessibility().show_memes_button(),
        stickers: accessibility().show_stickers_button(),
        emoji: accessibility().show_emoji_button(),
        send: accessibility().show_message_send_button(),
    };
    let placeholder = embedded.as_ref().map_or_else(|| placeholder_text(&channel, disabled), |embedded| embedded.placeholder.clone());
    let emoji_channel = channel.clone();
    let on_field_focus = with!((composer_key, embedded) move || {
        active_composer().focus(&composer_key);
        is_focused.set(true);
        if let Some(on_focus) = embedded.as_ref().and_then(|embedded| embedded.on_focus.as_ref()) {
            on_focus.call(());
        }
    });
    let reply_bar = referenced_message.clone().map(|message| {
        action_row(
            jsx! {
                <ReplyBar
                    replying_message_object={message}
                    should_reply_mention={replying.as_ref().is_some_and(|reply| reply.mentioning)}
                    set_should_reply_mention={move |mentioning| message_commands::set_reply_mentioning(channel_id, mentioning)}
                    channel={channel.clone()}
                    description_id={reply_description_id.clone()}
                />
            },
            "channel.textarea.composer-action-row",
        )
    });
    let param_bar = slash.active_slot.clone().map(|slot| {
        action_row(
            jsx! { <SlashCommandParamBar active_slot={slot} on_clear={clear_field_and_draft.clone()} /> },
            "channel.textarea.slash-command-action-row",
        )
    });
    let main = jsx! {
        <flx-channel-textarea-box
            className={cx![FLX, styles::mainWrapperDense, bare.then_some(styles::mainWrapperBare), input_disabled.then_some(wrapper_styles::disabled)]}
            data-flx="channel.lexical-channel-textarea-content.main-wrapper-dense">
            {(!bare).then(|| jsx! {
                <flx-channel-textarea-upload-column className={cx![FLX, styles::uploadButtonColumn, styles::sideButtonPadding]}
                    data-flx="channel.lexical-channel-textarea-content.upload-button-column">
                    <TextareaPlusButton
                        disabled={input_disabled}
                        has_slash_command={slash.has_slots}
                        on_clear_slash_command={clear_field_and_draft.clone()}
                        on_upload_file={upload_files.clone()}
                        menu={menu}
                    />
                </flx-channel-textarea-upload-column>
            })}
            <flx-channel-textarea-content ref={content_area} className={cx![FLX, styles::contentAreaDense]}
                data-flx="channel.lexical-channel-textarea-content.content-area-dense">
                <flx-channel-textarea-composer className={cx![FLX, lexical_styles::composerHost]}
                    data-flx="channel.lexical-channel-textarea-content.flx-channel-textarea-composer">
                    <WithComposerPills guild_id={channel.guild_id} channel_id={channel.id}>
                        <LexicalComposerInput
                            placeholder={placeholder}
                            disabled={input_disabled}
                            handle_ref={handle}
                            initial_value={initial.0.clone()}
                            initial_segments={initial.1.clone()}
                            slot_resolvers={use_memo(channel.guild_id, || slot_resolvers(&channel))}
                            plain_text={chat_input_settings().render_composer_as_plain_text()}
                            emoji_shortcode_resolver={move |name: String| {
                                rx::untracked(|| resolve_typed_emoji_token(&name, Some(&emoji_channel), emoji_channel.guild_id))
                            }}
                            submit_on_enter={embedded.as_ref().is_none_or(|embedded| embedded.submit_on_enter)}
                            max_wire_length={max_message_length}
                            silent_message_prefix={true}
                            focus_ring_target={ElementRef::from(container)}
                            focus_ring_enabled={!input_suppressed && accessibility().show_textarea_focus_ring()}
                            tab_index={disabled.then_some(0)}
                            class_name={lexical_styles::composerEditable}
                            aria_described_by={referenced_message.is_some().then(|| reply_description_id.clone())}
                            on_change={on_change}
                            suggestions={autocomplete.suggestions}
                            special_mentions_allowed={autocomplete.special_mentions_allowed}
                            on_cursor_move={autocomplete.on_cursor_move}
                            on_enter={on_submit.clone()}
                            on_arrow_up={on_arrow_up}
                            on_key_down={on_key_down}
                            on_focus={on_field_focus}
                            on_blur={Callback::<()>::new(move |()| is_focused.set(false))}
                            on_slash_command_state_change={move |state| slash_command.set(state)}
                        />
                    </WithComposerPills>
                </flx-channel-textarea-composer>
            </flx-channel-textarea-content>
            {(!bare).then(|| jsx! {
                <TextareaButtons
                    disabled={input_disabled}
                    show_all_buttons={show_all_buttons}
                    shown={shown}
                    expression_picker_open={is_picker_open}
                    selected_tab={expression_picker().selected_tab()}
                    is_slowmode_active={is_blocked_by_slowmode}
                    is_over_limit={is_over_limit}
                    has_content={has_message_content}
                    has_attachments={has_attachments}
                    expression_picker_trigger_ref={trigger}
                    invisible_expression_picker_trigger_ref={invisible_trigger}
                    on_expression_picker_toggle={on_picker_toggle}
                    on_submit={on_submit}
                />
            })}
        </flx-channel-textarea-box>
    };
    jsx! {
        <flx-channel-textarea ref={container}
            className={cx![
                FLX, wrapper_styles::r#box, wrapper_styles::composerRoot, wrapper_styles::wrapperSides, styles::textareaOuter,
                bare.then_some(styles::textareaOuterBare), (!bare).then_some(wrapper_styles::roundedAll), input_disabled.then_some(wrapper_styles::disabled),
                (!bare).then_some(styles::textareaOuterRow)
            ]}
            data-flx="channel.lexical-channel-textarea-content.textarea-outer">
            {(!bare).then(|| jsx! {
                <ComposerStatusRail channel={channel.clone()} slowmode={slowmode} shows_typing={is_channel} is_autocomplete_visible={is_autocomplete_visible} />
            })}
            {(reply_bar.is_some() || param_bar.is_some()).then(|| jsx! {
                <div className={wrapper_styles::composerActionStack} data-flx="channel.textarea.composer-action-stack">
                    {reply_bar}
                    {param_bar}
                </div>
            })}
            {has_attachments.then(|| section(
                jsx! { <ChannelAttachmentArea composer_key={composer_key.clone()} /> },
                styles::collapsibleSection,
            ))}
            {has_pending_sticker.then(|| section(
                jsx! { <ChannelStickersArea channel_id={channel_id} has_attachments={has_attachments} /> },
                styles::collapsibleSection,
            ))}
            {section(main, styles::inputSection)}
            <MessageCharacterCounter current_length={i64::from(content_length)} max_length={i64::from(max_message_length)} />
        </flx-channel-textarea>
    }
}
