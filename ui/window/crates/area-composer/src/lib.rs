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
pub mod voice;

use attachments::message_upload_progress::MessageUploadProgress;
use attachments::upload_manager::UploadManager;
use base::Id;
use components::channel_textarea::ChannelTextarea;
use components::editing_message_input::EditingMessageInput;
use components::lexical_channel_textarea_content::LexicalChannelTextareaContent;
use components::typing_users::{use_presentable_typing_users, TypingAnnouncer, TypingUsers};
use lexical::rich_text_field::RichTextFormField;
use state::{channels, slots, users, Channel, User};
use std::rc::Rc;
use typing::rolling_typing_text::get_rolling_typing_text;
use view::prelude::*;
use voice::voice_message_composer_modal::open_voice_message_composer_modal;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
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
    slots::COMMENT_INPUT.fill(|asked| view::jsx! { <components::comment_input::CommentInput asked={asked} /> });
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
    slots::EMBEDDED_COMPOSER.fill(embedded_composer);
    slots::RICH_TEXT_FIELD.fill(|field| jsx! { <RichTextFormField field={field} /> });
    slots::OPEN_VOICE_MESSAGE_COMPOSER.fill(open_voice_message_composer_modal);
    slots::MESSAGE_UPLOAD_PROGRESS.fill(message_upload_progress);
    slots::UPLOAD_MANAGER.fill(upload_manager);
    slots::CHANNEL_TEXTAREA.fill(channel_textarea);
    slots::EDITING_MESSAGE_INPUT.fill(editing_message_input);
    slots::TYPING_USERS_LINE.fill(typing_users_line);
    slots::TYPING_ANNOUNCER.fill(typing_announcer);
    slots::TYPING_USERS.fill(typing_users);
    slots::TYPING_TEXT.fill(typing_text);
}

fn message_upload_progress(slots::MessageUpload { message, attachment }: slots::MessageUpload) -> Node {
    jsx! { <MessageUploadProgress message={message} attachment={attachment} /> }
}

fn upload_manager(asked: slots::UploadManager) -> Node {
    let slots::UploadManager { channel, can_attach_files, can_send_messages } = asked;
    jsx! { <UploadManager channel={channel} can_attach_files={can_attach_files} can_send_messages={can_send_messages} /> }
}

fn channel_textarea((channel, input_suppressed): (Rc<Channel>, bool)) -> Node {
    jsx! { <ChannelTextarea channel={channel} input_suppressed={input_suppressed} /> }
}

fn embedded_composer((channel, disabled, embedded): (Rc<Channel>, bool, slots::EmbeddedComposer)) -> Node {
    jsx! {
        <LexicalChannelTextareaContent account_key={users().view_account_key()} channel={channel} disabled={disabled}
            input_suppressed={false} embedded={embedded} />
    }
}

fn editing_message_input(asked: slots::EditingMessageInput) -> Node {
    let slots::EditingMessageInput { channel, message, on_cancel, on_submit } = asked;
    let key = message.id;
    jsx! { <EditingMessageInput key={key} channel={channel} message={message} on_cancel={on_cancel} on_submit={on_submit} /> }
}

fn typing_users_line((channel, width_of): (Rc<Channel>, ElementRef)) -> Node {
    jsx! { <TypingUsers channel={channel} width_of={width_of} /> }
}

fn typing_announcer(channel: Rc<Channel>) -> Node {
    jsx! { <TypingAnnouncer channel={channel} /> }
}

fn typing_users(channel_id: Id) -> Vec<Rc<User>> {
    channels().get_channel(channel_id).map(|channel| use_presentable_typing_users(&channel)).unwrap_or_default()
}

fn typing_text((channel_id, users): (Id, Vec<Rc<User>>)) -> Node {
    match channels().get_channel(channel_id) {
        Some(channel) => get_rolling_typing_text(&users, &channel, false, None),
        None => Node::Empty,
    }
}
