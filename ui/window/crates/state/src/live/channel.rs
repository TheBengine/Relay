// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/events/*.ts

#[allow(unused_imports)] // a store's own method goes first
use crate::channel::awaited::*;
use crate::channel::channel_delete::cleanup_channel_local_state;
use crate::live::news::{tell, News};
use crate::*;
use base::constants::channel_constants::channel_types;
use base::wire;
use host::gateway::event;

pub(super) fn handle_channel_create(data: &wire::Channel) {
    channels().handle_channel_create(data);
    permission().handle_channel_update(data.id);
    read_states().handle_channel_create(data);
    guild_read_state().handle_generic_update(data.id);
    tell(News::PlacesChanged);
    if data.r#type.value() == Some(&channel_types::GUILD_STAGE_VOICE) {
        tell(News::StageChannelCreated(data.id));
    }
}

fn update(data: &wire::Channel) {
    match channels().get_channel(data.id) {
        Some(existing) => channels().handle_channel_create(&existing.with_updates(data).to_wire()),
        None => channels().handle_channel_create(data),
    }
    permission().handle_channel_update(data.id);
    guild_read_state().handle_generic_update(data.id);
}

fn tell_bitrate(data: &wire::Channel) {
    if data.bitrate.is_present() {
        tell(News::BitrateChanged(data.id));
    }
}

pub(super) fn handle_channel_update(data: &wire::Channel) {
    update(data);
    tell(News::PlacesChanged);
    tell_bitrate(data);
}

pub(super) fn handle_channel_update_bulk(data: &event::Channels) {
    for channel in &data.channels {
        update(channel);
        tell_bitrate(channel);
    }
    tell(News::PlacesChanged);
}

pub(super) fn handle_channel_delete(data: &wire::Channel) {
    channel_threads().handle_parent_delete(data.id);
    cleanup_channel_local_state(data);
    messaging_messages().handle_cleanup();
    tell(News::PlacesChanged);
}

pub(super) fn handle_channel_pins_update(data: &event::ChannelPins) {
    let last_pin = data.last_pin_timestamp.value().map(|when| when.ms());
    //LATER if let Some(last_pin) = last_pin {
    //LATER     read_states().handle_channel_pins_update(data.channel_id, last_pin);
    //LATER }
    channel_pins().handle_channel_pins_update(data.channel_id, last_pin);
}

pub(super) fn handle_channel_pins_ack(data: &event::ChannelPinsAck) {
    let _ = data;
    //LATER read_states().handle_channel_pins_ack(data.channel_id, data.timestamp.value().map(|when| when.ms()));
}
