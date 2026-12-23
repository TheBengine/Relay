// SPDX-License-Identifier: AGPL-3.0-or-later

//! P7: composer.

pub mod attachments;
pub mod components;
pub mod dialogs;
pub mod hooks;
pub mod lexical;
pub mod textarea;
pub mod typing;
pub mod utils;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    use state::slots;
    dialogs::register();
    slots::MESSAGE_UPLOAD_PROGRESS.fill(|slots::MessageUpload { message, attachment }| {
        view::jsx! { <attachments::message_upload_progress::MessageUploadProgress message={message} attachment={attachment} /> }
    });
    slots::UPLOAD_MANAGER.fill(|slots::UploadManager { channel, can_attach_files, can_send_messages }| {
        view::jsx! {
            <attachments::upload_manager::UploadManager
                channel={channel} can_attach_files={can_attach_files} can_send_messages={can_send_messages} />
        }
    });
    slots::CHANNEL_TEXTAREA.fill(|(channel, input_suppressed)| {
        view::jsx! { <components::channel_textarea::ChannelTextarea channel={channel} input_suppressed={input_suppressed} /> }
    });
    slots::EMBEDDED_COMPOSER.fill(|(channel, disabled, embedded)| {
        use components::lexical_channel_textarea_content::LexicalChannelTextareaContent;
        view::jsx! {
            <LexicalChannelTextareaContent account_key={state::users().view_account_key()} channel={channel} disabled={disabled}
                input_suppressed={false} embedded={embedded} />
        }
    });
    slots::EDITING_MESSAGE_INPUT.fill(|slots::EditingMessageInput { channel, message, on_cancel, on_submit }| {
        let key = message.id;
        view::jsx! {
            <components::editing_message_input::EditingMessageInput
                key={key} channel={channel} message={message} on_cancel={on_cancel} on_submit={on_submit} />
        }
    });
    slots::TYPING_USERS_LINE.fill(|(channel, width_of)| {
        view::jsx! { <components::typing_users::TypingUsers channel={channel} width_of={width_of} /> }
    });
    slots::TYPING_ANNOUNCER.fill(|channel| {
        view::jsx! { <components::typing_users::TypingAnnouncer channel={channel} /> }
    });
    slots::TYPING_USERS.fill(|id| {
        state::channels().get_channel(id).map(|channel| components::typing_users::use_presentable_typing_users(&channel)).unwrap_or_default()
    });
    slots::TYPING_TEXT.fill(|(id, users)| match state::channels().get_channel(id) {
        Some(channel) => typing::rolling_typing_text::get_rolling_typing_text(&users, &channel, false, None),
        None => view::Node::Empty,
    });
}
