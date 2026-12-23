// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageActionUtils.tsx

//! What the menu, the bar beside a message and the shortcuts do with it.

use crate::message_permissions::{get_message_permissions, is_embeds_suppressed};
use base::constants::channel_constants::{message_flags, message_states};
use base::{texts, tr, Id, Str};
use shared::messaging::message_copy_text_utils::refresh_attachment_urls_in_text;
use state::channel::channel_pins_commands;
use state::component_bus::{FocusTextarea, EMOJI_PICKER_OPEN, FOCUS_TEXTAREA, MESSAGE_REVEAL};
use state::messaging::{message_commands, saved_message_commands};
use state::notification::mention_reply_preference_utils::get_default_reply_mention;
use state::read_state::read_state_commands;
use state::slots::{
    self, AdjacentMessage, AskedOfMessage, ConfirmAboutMessage, MessageAbilities, MessageCommand, MessageForward,
    MessagePreview, PreviewPlace,
};
use state::{channels, message_edit, message_reply, messaging_messages, relationships, saved_messages, Channel, Message};
use std::rc::Rc;
use ui::commands::{modal_commands, text_copy_commands, toast_commands};
use ui::components::form::Switch;
use ui::dialogs::ConfirmModal;
use ui::ButtonVariant;
use view::prelude::*;
use wasm_bindgen::JsCast;

pub(crate) fn register() {
    slots::MESSAGE_COMMAND.fill(run);
    slots::ADJACENT_MESSAGE.fill(go_to_adjacent);
    slots::CONFIRM_ABOUT_MESSAGE.fill(confirm_about_message);
    slots::REPLY_TO_MESSAGE.fill(|(message, channel)| request_message_reply(&message, channel, None));
    slots::MESSAGE_ABILITIES.fill(|(message, channel)| {
        let may = get_message_permissions(&message, channel);
        // Relay has no forwarding, so only the shortcut opens that window (`relayOffers('forward')`).
        MessageAbilities { can_reply: may.is_some_and(|may| may.can_send_messages), can_forward: false }
    });
    slots::MESSAGE_PERMISSIONS.fill(|(message, channel)| {
        get_message_permissions(&message, Some(channel)).map(|may| slots::MessagePermissions {
            can_send_messages: may.can_send_messages,
            can_edit_message: may.can_edit_message,
        })
    });
}

fn run(asked: AskedOfMessage) {
    let AskedOfMessage { command, message, channel } = asked;
    match command {
        MessageCommand::Edit => {
            let may = || rx::untracked(|| get_message_permissions(&message, channel.clone()));
            if message.is_user_message() && may().is_some_and(|may| may.can_edit_message) {
                start_message_edit(&message);
            }
        }
        MessageCommand::Delete => request_delete_message(&message, false),
        MessageCommand::Pin => request_message_pin(&message, false),
        MessageCommand::React => {
            trigger_add_reaction(&message);
        }
        MessageCommand::Reply => request_message_reply(&message, channel, None),
        MessageCommand::Forward => request_message_forward(message, channel),
        MessageCommand::CopyText => request_copy_message_text(&message),
        MessageCommand::Speak => request_speak_message(&message),
        MessageCommand::MarkUnread => request_mark_message_unread(&message),
        MessageCommand::ToggleBookmark => request_toggle_bookmark(&message),
        MessageCommand::ToggleSuppressEmbeds => request_toggle_suppress_embeds(&message),
        // The page's address is this PC's own, so its links open nothing for others (`relayOffers('page_links')`).
        MessageCommand::CopyLink => {}
        MessageCommand::CopyId => request_copy_message_id(&message),
    }
}

pub fn get_effective_content(message: &Message) -> Str {
    if !message.content.is_empty() {
        return message.content.clone();
    }
    let snapshot = message.message_snapshots.as_ref().and_then(|snapshots| snapshots.first());
    snapshot.map(|snapshot| snapshot.content.clone()).unwrap_or_default()
}

/// Presses the button beside the message, or asks the message to open its picker.
pub fn trigger_add_reaction(message: &Message) -> bool {
    if message.is_client_system_message() {
        return false;
    }
    let button = web_sys::window().and_then(|window| window.document()).and_then(|document| {
        let element = document.query_selector(&format!("[data-message-id=\"{}\"]", message.id)).ok()??;
        element.query_selector("[data-action=\"message-add-reaction-button\"]").ok()?
    });
    let Some(button) = button.and_then(|button| button.dyn_into::<web_sys::HtmlElement>().ok()) else {
        EMOJI_PICKER_OPEN.dispatch(message.id);
        return false;
    };
    button.click();
    true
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

fn confirm_about_message(asked: ConfirmAboutMessage) {
    modal_commands::push(move || {
        let asked = asked.clone();
        let variant = if asked.primary_variant == "danger" { ButtonVariant::Danger } else { ButtonVariant::Primary };
        let message = asked.message.clone();
        let preview = channels().get_channel(message.channel_id).map(|channel| {
            slots::MESSAGE_PREVIEW.call(MessagePreview { channel, message, place: PreviewPlace::Question })
        });
        let switch = asked.toggle_switch.map(|label| {
            Callback::new(move |(value, on_change): (bool, Callback<bool>)| jsx! {
                <Switch value={value} onChange={on_change} label={&label} compact={true}
                    data-flx="messaging.message-commands.safety-team-report-switch.switch" />
            })
        });
        let on_primary = asked.on_primary;
        jsx! {
            <ConfirmModal title={asked.title} description={asked.description} messagePreview={preview.unwrap_or(Node::Empty)}
                primaryText={asked.primary_text} primaryVariant={variant} toggleSwitchContent={switch}
                onPrimary={move |checked: bool| ui::utils::work({
                    on_primary(checked);
                    std::future::ready(())
                })}
                showShiftBypassConfirmationTip={asked.show_shift_bypass_confirmation_tip} />
        }
    });
}

/// `shift`: without asking.
pub fn request_message_pin(message: &Rc<Message>, shift: bool) {
    let (channel_id, id, pinned) = (message.channel_id, message.id, message.pinned);
    let change = move || {
        view::spawn(async move {
            if pinned {
                channel_pins_commands::unpin(channel_id, id).await;
            } else {
                channel_pins_commands::pin(channel_id, id).await;
            }
        });
    };
    if shift {
        return change();
    }
    let (title, description, primary_text) = if pinned {
        (tr!(texts::UNPIN_MESSAGE), tr!("Unpin this message?"), tr!("Unpin"))
    } else {
        (tr!("Pin message"), tr!("Pin this message to the channel for everyone to see."), tr!("Pin"))
    };
    confirm_about_message(ConfirmAboutMessage {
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

/// `mention`: what to do where the person has set nothing.
pub fn request_message_reply(message: &Message, source_channel: Option<Rc<Channel>>, mention: Option<bool>) {
    if message.is_client_system_message() {
        return;
    }
    let mentioning = rx::untracked(|| {
        let channel = source_channel.or_else(|| channels().get_channel(message.channel_id))?;
        Some(get_default_reply_mention(message.author.id, message.is_current_user_author(), channel.guild_id, mention))
    });
    if let Some(mentioning) = mentioning {
        message_commands::start_reply(message.channel_id, message.id, mentioning);
    }
}

fn find_adjacent_message(messages: Vec<Rc<Message>>, current: Option<Id>, next: bool) -> Option<Rc<Message>> {
    let at = current.and_then(|current| messages.iter().position(|message| message.id == current));
    match at {
        None => messages.last().cloned(),
        Some(at) if next => messages.get(at + 1).cloned(),
        Some(at) => messages.get(at.saturating_sub(1)).cloned(),
    }
}

fn may_be_chosen(message: &Message, edit: bool) -> bool {
    let is_written = &*message.state == message_states::SENT && message.is_user_message() && !message.is_client_system_message();
    is_written
        && if edit {
            message.is_current_user_author() && message.message_snapshots.is_none()
        } else {
            !relationships().is_blocked(message.author.id)
        }
}

fn go_to_adjacent(AdjacentMessage { channel, edit, next }: AdjacentMessage) {
    let current = rx::untracked(|| match edit {
        true => message_edit().get_editing_message_id(channel),
        false => message_reply().get_replying_message(channel).map(|reply| reply.message_id),
    });
    let found = rx::untracked(|| {
        let mut messages = messaging_messages().get_messages(channel).to_array();
        messages.retain(|message| may_be_chosen(message, edit));
        let message = find_adjacent_message(messages, current, next)?;
        let may = get_message_permissions(&message, None);
        Some((message, may))
    });
    let Some((message, may)) = found else {
        if !edit {
            message_commands::stop_reply(channel);
        } else if current.is_some() {
            message_commands::stop_edit(channel);
            FOCUS_TEXTAREA.dispatch(FocusTextarea { channel: Some(channel), enter_keyboard_mode: false });
        }
        return;
    };
    if !may.is_some_and(|may| if edit { may.can_edit_message } else { may.can_send_messages }) {
        return;
    }
    if edit {
        message_commands::start_edit(channel, message.id, &message.content);
    } else {
        request_message_reply(&message, None, None);
    }
    MESSAGE_REVEAL.dispatch((channel, message.id));
}

pub fn request_message_forward(message: Rc<Message>, source_channel: Option<Rc<Channel>>) {
    slots::FORWARD_MESSAGE.call(MessageForward {
        message,
        source_channel,
        attachment_ids: Vec::new(),
        embed_indices: Vec::new(),
        on_success: None,
    });
}

pub fn request_copy_message_text(message: &Message) {
    let content = get_effective_content(message);
    if content.is_empty() {
        return;
    }
    view::spawn(async move {
        let text = refresh_attachment_urls_in_text(&content).await;
        text_copy_commands::copy(&text, false).await;
    });
}

pub fn request_copy_message_id(message: &Message) {
    let id = message.id.to_string();
    view::spawn(async move {
        text_copy_commands::copy(&id, false).await;
    });
}

pub fn request_mark_message_unread(message: &Message) {
    let (channel_id, id) = (message.channel_id, message.id);
    view::spawn(async move {
        let _ = read_state_commands::mark_as_unread(channel_id, id).await;
    });
}

pub fn request_toggle_bookmark(message: &Message) {
    if message.is_client_system_message() {
        return;
    }
    let (channel_id, id) = (message.channel_id, message.id);
    view::spawn(async move {
        saved_message_commands::ensure_all_loaded().wait().await;
        let _ = if rx::untracked(|| saved_messages().is_saved(id)) {
            saved_message_commands::remove(id).await
        } else {
            saved_message_commands::create(channel_id, id).await
        };
    });
}

pub fn request_toggle_suppress_embeds(message: &Message) {
    let suppressed = is_embeds_suppressed(message);
    let flags = message.flags ^ message_flags::SUPPRESS_EMBEDS;
    let (channel_id, id) = (message.channel_id, message.id);
    view::spawn(async move {
        message_commands::edit(channel_id, id, None, Some(flags), None, None).await;
        toast_commands::success(if suppressed { tr!("Embeds unsuppressed") } else { tr!("Embeds suppressed") });
    });
}

pub fn request_speak_message(message: &Message) {
    let guild = rx::untracked(|| channels().get_channel(message.channel_id)).and_then(|channel| channel.guild_id);
    slots::SPEAK_TEXT.call((get_effective_content(message), guild));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(id: u64) -> Rc<Message> {
        Rc::new(Message::new(&base::wire::Message { id: Id(id), ..Default::default() }))
    }

    #[test]
    fn steps_through_messages() {
        let step = |current: Option<u64>, next| {
            let messages = vec![message(1), message(2), message(3)];
            find_adjacent_message(messages, current.map(Id), next).map(|found| found.id)
        };
        assert_eq!(step(None, false), Some(Id(3)));
        assert_eq!(step(Some(9), true), Some(Id(3)));
        assert_eq!(step(Some(2), false), Some(Id(1)));
        assert_eq!(step(Some(1), false), Some(Id(1)));
        assert_eq!(step(Some(3), true), None);
    }
}
