// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageActionUtils.tsx

//! What can be done with a message, and doing it. What `relayOffers` denies is left out where it was asked:
//! publishing, hiding link previews, deleting one file, addresses of messages, and forwarding but by its shortcut.

use base::constants::channel_constants::{message_flags, message_states, message_types};
use base::constants::guild_constants::guild_operations;
use base::constants::thread_constants::TEXT_THREAD_PARENT_CHANNEL_TYPES;
use base::rules::guild::is_deletable;
use base::{tr, Id, Permissions, Str};
use shared::messaging::message_copy_text_utils::refresh_attachment_urls_in_text;
use state::channel::channel_pins_commands;
use state::channel::channel_utils::is_system_dm_channel;
use state::component_bus::{FocusTextarea, EMOJI_PICKER_OPEN, FOCUS_TEXTAREA, MESSAGE_REVEAL};
use state::emoji::emoji_types::FlatEmoji;
use state::messaging::message_retry_utils::retry_failed_message;
use state::messaging::reaction_utils::to_reaction_emoji;
use state::messaging::{message_commands, reaction_commands, saved_message_commands};
use state::notification::mention_reply_preference_utils::get_default_reply_mention;
use state::permissions::permission::On;
use state::read_state::read_state_commands;
use state::slots::{self, AdjacentMessage, AskedOfMessage, ConfirmAboutMessage, MessageCommand, Speech};
use state::threads::thread_action_rules::{can_create_thread_in, can_write_in_thread, ThreadCreateKind, ThreadWriteAction};
use state::{
    channel_threads, channels, guild_members, guild_verification, guilds, message_edit, message_reply, messaging_messages, permission,
    relationships, saved_messages, thread_guilds, users, Channel, Message,
};
use std::rc::Rc;
use ui::commands::{text_copy_commands, toast_commands};
use view::prelude::*;

/// The text, or that of the message it forwards.
pub fn get_effective_content(message: &Message) -> Str {
    if !message.content.is_empty() {
        return message.content.clone();
    }
    let first = message.message_snapshots.as_ref().and_then(|snapshots| snapshots.first());
    first.and_then(|snapshot| (!snapshot.content.is_empty()).then(|| snapshot.content.clone())).unwrap_or_default()
}

/// Clicks the button of the message's bar, or asks the bar to open the picker when there is no such button.
pub fn trigger_add_reaction(message: &Message) {
    if message.is_client_system_message() {
        return;
    }
    let find = format!("[data-message-id=\"{}\"]", message.id);
    let element = dom::document().query_selector(&find).ok().flatten();
    let button = element.and_then(|element| element.query_selector("[data-action=\"message-add-reaction-button\"]").ok()?);
    match button.and_then(|button| button.dyn_into::<HtmlElement>().ok()) {
        Some(button) => button.click(),
        None => EMOJI_PICKER_OPEN.dispatch(message.id),
    }
}

/// `MessagePermissions`
#[derive(Clone, PartialEq)]
pub struct MessageRights {
    pub channel: Rc<Channel>,
    pub can_send_messages: bool,
    pub can_add_reactions: bool,
    pub can_edit_message: bool,
    pub can_delete_message: bool,
    pub can_pin_message: bool,
    pub can_create_thread: bool,
    pub is_previewing: bool,
}

fn can_create_thread_from_message(message: &Message, channel: &Channel) -> bool {
    thread_guilds().is_active(channel.guild_id)
        && TEXT_THREAD_PARENT_CHANNEL_TYPES.contains(&channel.kind)
        && message.state == message_states::SENT
        && message.is_user_message()
        && !message.is_client_system_message()
        && !channel_threads().has_thread(message.id)
        && can_create_thread_in(channel, ThreadCreateKind::FromMessage)
}

/// `getMessagePermissions`: `source_channel`, or the channel the store knows; without one nothing can be said.
pub fn get_message_permissions(message: &Message, source_channel: Option<&Rc<Channel>>) -> Option<MessageRights> {
    let channel = source_channel.cloned().or_else(|| channels().get_channel(message.channel_id))?;
    let is_dm = channel.guild_id.is_none();
    let guild = channel.guild_id.and_then(|id| guilds().get_guild(id));
    let is_off = |operation: u32| guild.as_ref().is_some_and(|guild| guild.disabled_operations & operation != 0);
    let may = |permissions: Permissions| permission().can(permissions, On::Channel(message.channel_id));
    let interactions_blocked = is_system_dm_channel(&channel);
    let is_client_system = message.is_client_system_message();
    let passes_verification = channel.guild_id.is_none_or(|guild| guild_verification().can_access_guild(guild));
    let send_message_disabled = is_off(guild_operations::SEND_MESSAGE);
    let me = users().current_user_id();
    let is_timed_out = guild.as_ref().is_some_and(|guild| guild_members().is_user_timed_out(Some(guild.id), me));
    let can_act = !interactions_blocked && !send_message_disabled;
    let writes = |action: ThreadWriteAction| !channel.is_thread() || can_write_in_thread(&channel, action);
    Some(MessageRights {
        can_send_messages: !is_client_system
            && !interactions_blocked
            && (is_dm || (!send_message_disabled && may(Permissions::SEND_MESSAGES) && passes_verification)),
        can_add_reactions: !is_client_system
            && message.kind != message_types::THREAD_STARTER_MESSAGE
            && !interactions_blocked
            && !relationships().is_blocked(message.author.id)
            && (is_dm
                || (!is_off(guild_operations::REACTIONS)
                    && may(Permissions::ADD_REACTIONS)
                    && passes_verification
                    && !is_timed_out))
            && writes(ThreadWriteAction::React),
        can_edit_message: can_act
            && message.is_current_user_author()
            && message.poll.is_none()
            && writes(ThreadWriteAction::Edit),
        can_delete_message: can_act
            && is_deletable(message.kind)
            && (message.is_current_user_author() || (!is_dm && may(Permissions::MANAGE_MESSAGES))),
        can_pin_message: can_act && (is_dm || may(Permissions::PIN_MESSAGES)) && writes(ThreadWriteAction::Pin),
        can_create_thread: can_create_thread_from_message(message, &channel),
        is_previewing: guild.is_some_and(|guild| guild.visiting),
        channel,
    })
}

pub fn toggle_reaction(message: &Message, emoji: &FlatEmoji) {
    if message.is_client_system_message() {
        return;
    }
    let emoji = to_reaction_emoji(emoji);
    if message.reaction(&emoji).is_some_and(|reaction| reaction.me.or(false)) {
        reaction_commands::remove_reaction(message.channel_id, message.id, &emoji, None);
    } else {
        reaction_commands::add_reaction(message.channel_id, message.id, &emoji);
    }
}

pub fn start_message_edit(message: &Message) {
    if message.message_snapshots.is_none() {
        message_commands::start_edit(message.channel_id, message.id, &message.content);
    }
}

pub fn request_delete_message(message: &Rc<Message>, bypass_confirm: bool) {
    if bypass_confirm {
        message_commands::remove(message.channel_id, message.id);
    } else {
        message_commands::show_delete_confirmation(message, None, true);
    }
}

pub fn retry_message(message: &Message) {
    retry_failed_message(message);
}

pub fn delete_failed_message(message: &Message) {
    message_commands::delete_local(message.channel_id, message.id);
}

/// Asks first, unless Shift is held.
pub fn request_message_pin(message: &Rc<Message>, shift_key: bool) {
    let (channel_id, message_id, pinned) = (message.channel_id, message.id, message.pinned);
    let change = move || {
        view::spawn(async move {
            if pinned {
                channel_pins_commands::unpin(channel_id, message_id).await;
            } else {
                channel_pins_commands::pin(channel_id, message_id).await;
            }
        });
    };
    if shift_key {
        return change();
    }
    let (title, description, primary_text) = if pinned {
        (tr!("Unpin message"), tr!("Unpin this message?"), tr!("Unpin"))
    } else {
        (tr!("Pin message"), tr!("Pin this message to the channel for everyone to see."), tr!("Pin"))
    };
    slots::CONFIRM_ABOUT_MESSAGE.call(ConfirmAboutMessage {
        title,
        description,
        message: message.clone(),
        primary_text,
        primary_variant: "primary",
        toggle_switch: None,
        on_primary: Rc::new(move |_| change()),
        show_shift_bypass_confirmation_tip: true,
    });
}

/// `mention`: what counts when neither the author nor their settings say anything.
pub fn request_message_reply(message: &Message, source_channel: Option<&Rc<Channel>>, mention: Option<bool>) {
    if message.is_client_system_message() {
        return;
    }
    let Some(channel) = source_channel.cloned().or_else(|| channels().get_channel(message.channel_id)) else { return };
    let mentions = get_default_reply_mention(message.author.id, message.is_current_user_author(), channel.guild_id, mention);
    message_commands::start_reply(message.channel_id, message.id, mentions);
}

/// Of the button and the menu, where Shift means: do not mention.
pub fn reply_from_event(message: &Message, source_channel: Option<&Rc<Channel>>, event: &MouseEvent) {
    let in_community = source_channel.is_some_and(|channel| channel.guild_id.is_some());
    let mention = !event.shift_key() && !message.is_current_user_author() && in_community;
    request_message_reply(message, source_channel, Some(mention));
}

pub fn request_copy_message_text(message: &Message) {
    let content = get_effective_content(message);
    if !content.is_empty() {
        view::spawn(async move {
            text_copy_commands::copy(&refresh_attachment_urls_in_text(&content).await, false).await;
        });
    }
}

pub fn request_mark_message_unread(message: &Message) {
    let (channel_id, message_id) = (message.channel_id, message.id);
    view::spawn(async move {
        let _ = read_state_commands::mark_as_unread(channel_id, message_id).await;
    });
}

/// A failure is only logged, as in the source.
pub fn set_message_bookmark(message: &Message, saved: bool) {
    if message.is_client_system_message() {
        return;
    }
    let (channel_id, message_id) = (message.channel_id, message.id);
    view::spawn(async move {
        let _ = if saved {
            saved_message_commands::create(channel_id, message_id).await
        } else {
            saved_message_commands::remove(message_id).await
        };
    });
}

fn request_toggle_bookmark(message: Rc<Message>) {
    if message.is_client_system_message() {
        return;
    }
    view::spawn(async move {
        saved_message_commands::ensure_all_loaded().wait().await;
        let is_saved = untracked(|| saved_messages().is_saved(message.id));
        set_message_bookmark(&message, !is_saved);
    });
}

fn request_toggle_suppress_embeds(message: &Message) {
    let (channel_id, message_id, flags) = (message.channel_id, message.id, message.flags);
    let suppressed = flags & message_flags::SUPPRESS_EMBEDS != 0;
    view::spawn(async move {
        message_commands::edit(channel_id, message_id, None, Some(flags ^ message_flags::SUPPRESS_EMBEDS), None, None).await;
        toast_commands::success(if suppressed { tr!("Embeds unsuppressed") } else { tr!("Embeds suppressed") });
    });
}

pub fn request_speak_message(message: &Message) {
    let guild = channels().get_channel(message.channel_id).and_then(|channel| channel.guild_id);
    slots::SPEAK_TEXT.call((get_effective_content(message), guild));
}

pub fn speech() -> Speech {
    if slots::SPEECH.is_filled() { slots::SPEECH.call(()) } else { Speech::default() }
}

/// The message before or after `current`, else the last of those that fit.
fn find_adjacent_message(channel_id: Id, current: Option<Id>, next: bool, fits: impl Fn(&Message) -> bool) -> Option<Rc<Message>> {
    let candidates: Vec<_> = messaging_messages().get_messages(channel_id).to_array().into_iter().filter(|message| fits(message)).collect();
    let index = current.and_then(|id| candidates.iter().position(|message| message.id == id));
    match index {
        None => candidates.last().cloned(),
        Some(index) if next => candidates.get(index + 1).cloned(),
        Some(index) => candidates.get(index.saturating_sub(1)).cloned(),
    }
}

fn is_from_a_person(message: &Message) -> bool {
    message.state == message_states::SENT && message.is_user_message() && !message.is_client_system_message()
}

fn request_adjacent_message_reply(channel_id: Id, next: bool) {
    let current = message_reply().get_replying_message(channel_id).map(|reply| reply.message_id);
    let fits = |message: &Message| is_from_a_person(message) && !relationships().is_blocked(message.author.id);
    let Some(message) = find_adjacent_message(channel_id, current, next, fits) else {
        return message_commands::stop_reply(channel_id);
    };
    if get_message_permissions(&message, None).is_some_and(|may| may.can_send_messages) {
        request_message_reply(&message, None, None);
        MESSAGE_REVEAL.dispatch((channel_id, message.id));
    }
}

fn start_adjacent_message_edit(channel_id: Id, next: bool) {
    let current = message_edit().get_editing_message_id(channel_id);
    let fits = |message: &Message| {
        is_from_a_person(message) && message.is_current_user_author() && message.message_snapshots.is_none()
    };
    let Some(message) = find_adjacent_message(channel_id, current, next, fits) else {
        if current.is_some() {
            message_commands::stop_edit(channel_id);
            FOCUS_TEXTAREA.dispatch(FocusTextarea { channel: Some(channel_id), ..Default::default() });
        }
        return;
    };
    if get_message_permissions(&message, None).is_some_and(|may| may.can_edit_message) {
        message_commands::start_edit(channel_id, message.id, &message.content);
        MESSAGE_REVEAL.dispatch((channel_id, message.id));
    }
}

/// The handlers of messageHandlers.ts, which registers them for the shortcuts.
pub fn run_message_command(AskedOfMessage { command, message, channel }: AskedOfMessage) {
    untracked(|| match command {
        MessageCommand::Edit => {
            let may = get_message_permissions(&message, channel.as_ref());
            if message.is_user_message() && may.is_some_and(|may| may.can_edit_message) {
                start_message_edit(&message);
            }
        }
        MessageCommand::Delete => request_delete_message(&message, false),
        MessageCommand::Pin => request_message_pin(&message, false),
        MessageCommand::React => trigger_add_reaction(&message),
        MessageCommand::Reply => request_message_reply(&message, channel.as_ref(), None),
        MessageCommand::Forward => slots::FORWARD_MESSAGE.call(slots::MessageForward {
            message,
            source_channel: channel,
            attachment_ids: Vec::new(),
            embed_indices: Vec::new(),
            on_success: None,
        }),
        MessageCommand::CopyText => request_copy_message_text(&message),
        MessageCommand::Speak => request_speak_message(&message),
        MessageCommand::MarkUnread => request_mark_message_unread(&message),
        MessageCommand::ToggleBookmark => request_toggle_bookmark(message),
        MessageCommand::ToggleSuppressEmbeds => request_toggle_suppress_embeds(&message),
        // The address of a page is this computer's own.
        MessageCommand::CopyLink => {}
        MessageCommand::CopyId => {
            let id = message.id.to_string();
            view::spawn(async move {
                text_copy_commands::copy(&id, false).await;
            });
        }
    });
}

pub fn go_to_adjacent_message(AdjacentMessage { channel, edit, next }: AdjacentMessage) {
    untracked(|| if edit {
        start_adjacent_message_edit(channel, next);
    } else {
        request_adjacent_message_reply(channel, next);
    });
}
