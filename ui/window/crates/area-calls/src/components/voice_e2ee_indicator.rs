// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/VoiceE2EEIndicator.tsx and relay/voice/RelayCallEncryption.ts

use crate::engine::connection::connection;
use crate::relay::call_state::relay_call_state;
use base::{tr, Id};
use css::VoiceE2EEIndicator as styles;
use std::rc::Rc;
use ::state::relay::relay_messaging::{relay_messaging, Level};
use ::state::{channels, guilds, Channel};
use view::prelude::*;

const RELAY_FEATURE_OPEN: &str = "RELAY_OPEN";

/// Calls of an Open community are not encrypted from end to end, all others are.
pub fn is_relay_call_encrypted(guild: Option<Id>, channel: Id) -> bool {
    match guild {
        Some(guild) => guilds().get_guild(guild).is_some_and(|guild| !guild.has_feature(RELAY_FEATURE_OPEN)),
        None => relay_messaging().direct_level(channel) == Some(Level::Protected),
    }
}
pub fn is_channel_call_encrypted(channel: Id) -> bool {
    is_relay_call_encrypted(channels().get_channel(channel).and_then(|channel| channel.guild_id), channel)
}

/// Says that nobody else can listen, or that the sound waits for a new key.
#[component]
pub fn VoiceE2EEIndicator(channel: Rc<Channel>) -> Node {
    if !is_relay_call_encrypted(channel.guild_id, channel.id) {
        return Node::Empty;
    }
    let paused = relay_call_state().encryption_paused().filter(|_| connection().channel() == Some(channel.id));
    let is_call = channel.guild_id.is_none();
    let text = match (paused.is_none(), is_call) {
        (true, true) => tr!("This call is end-to-end encrypted."),
        (true, false) => tr!("Microphone, camera, and screen share content are end-to-end encrypted."),
        (false, true) => tr!("End-to-end encryption is unavailable because an unsupported participant is in this call."),
        (false, false) => tr!("End-to-end encryption is unavailable because an unsupported participant is in this voice channel."),
    };
    let state = if paused.is_none() { "encrypted" } else { "broken" };
    let variant = if is_call { "call" } else { "voice_channel" };
    jsx! {
        <div className={if paused.is_none() { styles::indicatorEncrypted } else { styles::indicatorBroken }} role="status" title={paused}
            data-flx={format!("voice.voice-e2ee-indicator.{state}.{variant}")}>{text}</div>
    }
}
