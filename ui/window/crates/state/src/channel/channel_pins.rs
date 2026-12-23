// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/ChannelPins.ts

use crate::messaging::messaging_message::MessageOptions;
use crate::Message;
use base::{wire, Id};
use rx::{untracked, ObsMap};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelPinEntry {
    pub message: Rc<Message>,
    pub pinned_at: f64,
}

/// A pinned message as the server lists it.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct WirePin {
    pub message: wire::Message,
    #[serde(default)]
    pub pinned_at: wire::Field<wire::When>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ChannelPinState {
    fetched: bool,
    has_more: bool,
    is_loading: bool,
    last_pin_timestamp: Option<f64>,
    failed: bool,
}

const DEFAULT_STATE: ChannelPinState =
    ChannelPinState { fetched: false, has_more: true, is_loading: false, last_pin_timestamp: None, failed: false };

#[derive(Default)]
pub struct ChannelPinsStore {
    channel_pins: ObsMap<Id, Rc<[ChannelPinEntry]>>,
    channel_state: ObsMap<Id, ChannelPinState>,
}

fn message(from: &wire::Message) -> Rc<Message> {
    Rc::new(Message::with_options(from, MessageOptions { preserve_missing_reactions: true, ..Default::default() }))
}

impl ChannelPinsStore {
    fn state(&self, channel_id: Id) -> ChannelPinState {
        self.channel_state.get(&channel_id).unwrap_or(DEFAULT_STATE)
    }
    pub fn is_fetched(&self, channel_id: Id) -> bool {
        self.state(channel_id).fetched
    }
    pub fn get_pins(&self, channel_id: Id) -> Rc<[ChannelPinEntry]> {
        self.channel_pins.get(&channel_id).unwrap_or_default()
    }
    pub fn get_has_more(&self, channel_id: Id) -> bool {
        self.state(channel_id).has_more
    }
    pub fn get_is_loading(&self, channel_id: Id) -> bool {
        self.state(channel_id).is_loading
    }
    pub fn get_oldest_pinned_at(&self, channel_id: Id) -> Option<f64> {
        self.get_pins(channel_id).last().map(|pin| pin.pinned_at)
    }

    fn known_state(&self, channel_id: Id) -> ChannelPinState {
        untracked(|| self.state(channel_id))
    }

    pub fn handle_fetch_pending(&self, channel_id: Id) {
        self.channel_state.insert(channel_id, ChannelPinState { is_loading: true, failed: false, ..self.known_state(channel_id) });
    }

    pub fn handle_channel_pins_fetch_success(&self, channel_id: Id, pins: &[WirePin], has_more: bool) {
        let state = self.known_state(channel_id);
        let is_load_more = state.fetched && state.is_loading;
        let mut all = if is_load_more { untracked(|| self.get_pins(channel_id)).to_vec() } else { Vec::new() };
        all.extend(pins.iter().map(|pin| {
            let at = pin.pinned_at.value().or(pin.message.timestamp.value());
            ChannelPinEntry { message: message(&pin.message), pinned_at: at.map_or_else(base::time::now, |at| at.ms()) }
        }));
        let newest = pins.first().and_then(|pin| pin.pinned_at.value()).map(|at| at.ms());
        rx::batch(|| {
            self.channel_pins.insert_always(channel_id, all.into());
            let last_pin_timestamp = newest.or(state.last_pin_timestamp);
            let state = ChannelPinState { fetched: true, has_more, is_loading: false, last_pin_timestamp, failed: false };
            self.channel_state.insert(channel_id, state);
        });
    }

    pub fn handle_channel_pins_fetch_error(&self, channel_id: Id) {
        let state = self.known_state(channel_id);
        let state = ChannelPinState { is_loading: false, has_more: false, fetched: true, failed: true, ..state };
        self.channel_state.insert(channel_id, state);
    }

    pub fn handle_gateway_ready(&self) {
        rx::batch(|| {
            self.channel_pins.clear();
            self.channel_state.clear();
        });
    }

    pub fn handle_channel_delete(&self, channel: &wire::Channel) {
        rx::batch(|| {
            self.channel_pins.remove(&channel.id);
            self.channel_state.remove(&channel.id);
        });
    }

    pub fn handle_channel_pins_update(&self, channel_id: Id, last_pin_timestamp: Option<f64>) {
        rx::batch(|| {
            self.channel_state.insert(channel_id, ChannelPinState { last_pin_timestamp, ..DEFAULT_STATE });
            self.channel_pins.insert_always(channel_id, Rc::default());
        });
    }

    /// The pins of a channel and where the message stands among them.
    fn find(&self, channel_id: Id, message_id: Id) -> (Vec<ChannelPinEntry>, Option<usize>) {
        let pins = untracked(|| self.get_pins(channel_id)).to_vec();
        let at = pins.iter().position(|pin| pin.message.id == message_id);
        (pins, at)
    }

    pub fn handle_message_update(&self, update: &wire::Message) {
        let (mut pins, at) = self.find(update.channel_id, update.id);
        let pinned = update.pinned.or(false);
        let told = update.flags.is_present();
        match at {
            None if !(told && pinned) => return,
            None => {
                let pinned_at = self.known_state(update.channel_id).last_pin_timestamp.unwrap_or_else(base::time::now);
                pins.insert(0, ChannelPinEntry { message: message(update), pinned_at });
            }
            Some(at) if told && !pinned => {
                pins.remove(at);
            }
            Some(at) => {
                if let Some(pin) = pins.get_mut(at) {
                    pin.message = Rc::new(pin.message.with_updates(update));
                }
            }
        }
        self.channel_pins.insert_always(update.channel_id, pins.into());
    }

    pub fn handle_message_delete(&self, channel_id: Id, message_id: Id) {
        let (mut pins, at) = self.find(channel_id, message_id);
        if let Some(at) = at {
            pins.remove(at);
            self.channel_pins.insert_always(channel_id, pins.into());
        }
    }

    /// A new record of the message, so that whoever shows it looks at its reactions again.
    fn touch_message_in_channel(&self, channel_id: Id, message_id: Id) {
        let (mut pins, at) = self.find(channel_id, message_id);
        if let Some(pin) = at.and_then(|at| pins.get_mut(at)) {
            pin.message = Rc::new((*pin.message).clone());
            self.channel_pins.insert_always(channel_id, pins.into());
        }
    }

    pub fn handle_message_reaction_add(&self, channel_id: Id, message_id: Id) {
        self.touch_message_in_channel(channel_id, message_id);
    }
    pub fn handle_message_reaction_remove(&self, channel_id: Id, message_id: Id) {
        self.touch_message_in_channel(channel_id, message_id);
    }
    pub fn handle_message_reaction_remove_all(&self, channel_id: Id, message_id: Id) {
        self.touch_message_in_channel(channel_id, message_id);
    }
    pub fn handle_message_reaction_remove_emoji(&self, channel_id: Id, message_id: Id) {
        self.touch_message_in_channel(channel_id, message_id);
    }
}

rx::store!(pub fn channel_pins() -> ChannelPinsStore = ChannelPinsStore::default(););
