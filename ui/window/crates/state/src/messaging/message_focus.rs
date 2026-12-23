// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/MessageFocus.ts

use crate::app::resettable_states::register;
use crate::messaging::awaited::*;
use crate::{messaging_messages, Channel, Message};
use base::Id;
use rx::Obs;
use std::rc::Rc;
use ui::state::keyboard_mode;

/// The message that the keyboard stands on.
#[derive(Default)]
pub struct MessageFocusStore {
    focused_channel_id: Obs<Option<Id>>,
    focused_channel: Obs<Option<Rc<Channel>>>,
    focused_message_id: Obs<Option<Id>>,
    focused_message: Obs<Option<Rc<Message>>>,
    retain_focus: Obs<bool>,
}

impl MessageFocusStore {
    pub fn focused_channel_id(&self) -> Option<Id> {
        self.focused_channel_id.get()
    }
    pub fn focused_message_id(&self) -> Option<Id> {
        self.focused_message_id.get()
    }
    pub fn retain_focus(&self) -> bool {
        self.retain_focus.get()
    }

    fn is_focused(&self, channel_id: Id, message_id: Id) -> bool {
        self.focused_channel_id.get_untracked() == Some(channel_id) && self.focused_message_id.get_untracked() == Some(message_id)
    }

    pub fn focus_message(&self, channel_id: Id, message_id: Id, message: Option<Rc<Message>>, channel: Option<Rc<Channel>>) {
        if !rx::untracked(|| keyboard_mode().enabled()) {
            return;
        }
        let same = self.is_focused(channel_id, message_id);
        rx::batch(|| {
            self.retain_focus.set(false);
            if !same || channel.is_some() {
                self.focused_channel.set(channel);
            }
            if !same || message.is_some() {
                self.focused_message.set(message);
            }
            self.focused_channel_id.set(Some(channel_id));
            self.focused_message_id.set(Some(message_id));
        });
    }

    pub fn blur_message(&self, channel_id: Id, message_id: Id) {
        if self.is_focused(channel_id, message_id) && !self.retain_focus.get_untracked() {
            self.clear_focus();
        }
    }

    /// Keeps the focus while the menu of the message is open.
    pub fn hold_context_focus(&self, channel_id: Id, message_id: Id, message: Option<Rc<Message>>, channel: Option<Rc<Channel>>) {
        if !rx::untracked(|| keyboard_mode().enabled()) {
            return;
        }
        rx::batch(|| {
            self.focus_message(channel_id, message_id, message, channel);
            self.retain_focus.set(true);
        });
    }

    pub fn release_context_focus(&self, channel_id: Id, message_id: Id) {
        if self.is_focused(channel_id, message_id) {
            self.retain_focus.set(false);
        }
    }

    pub fn clear_focused_message_if_matches(&self, channel_id: Id, message_id: Id) {
        if self.is_focused(channel_id, message_id) {
            self.clear_focus();
        }
    }

    pub fn clear_focus(&self) {
        rx::batch(|| {
            self.focused_channel_id.set(None);
            self.focused_channel.set(None);
            self.focused_message_id.set(None);
            self.focused_message.set(None);
            self.retain_focus.set(false);
        });
    }

    pub fn get_focused_channel(&self) -> Option<Rc<Channel>> {
        self.focused_channel.get().filter(|channel| self.focused_channel_id.get() == Some(channel.id))
    }

    pub fn get_focused_message(&self) -> Option<Rc<Message>> {
        let (channel_id, message_id) = (self.focused_channel_id.get()?, self.focused_message_id.get()?);
        let own = self.focused_message.get().filter(|message| message.id == message_id && message.channel_id == channel_id);
        own.or_else(|| messaging_messages().get_message(channel_id, message_id))
    }
}

rx::store!(pub fn message_focus() -> MessageFocusStore = MessageFocusStore::default(););

pub fn start() {
    rx::autorun(|| {
        if !keyboard_mode().enabled() {
            rx::untracked(|| message_focus().clear_focus());
        }
    })
    .forever();
    register("MessageFocus", || message_focus().clear_focus());
}
