// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/VoiceReconnectionManager.tsx

// The question whether the page may play sound is left out: Relay's engine plays it, not the page.

use crate::engine::connection::{connection, Place};
use crate::engine::media_engine::{media_engine, ConnectOptions};
use host::log::Logger;
use view::prelude::*;

const LOGGER: Logger = Logger::new("VoiceReconnectionManager");
const RECONNECT_DELAY_MS: i32 = 1500;

/// Goes back once into the voice channel this window was in when it was closed or lost its connection.
#[component]
pub fn VoiceReconnectionManager() -> Node {
    let has_attempted = use_ref(|| false);
    let last = connection().last_connected_channel().and_then(|Place { guild, channel }| Some((guild?, channel)));
    let should_reconnect = connection().should_auto_reconnect();
    let is_online = host::gateway::connection().ready.get();
    use_effect((last, should_reconnect, is_online), move || {
        let (guild, channel) = last.filter(|_| is_online && should_reconnect && !has_attempted.get())?;
        LOGGER.info("trying to go back to the last voice channel");
        has_attempted.set(true);
        Some(Timer::after(RECONNECT_DELAY_MS, move || {
            if rx::untracked(|| connection().should_auto_reconnect()) {
                media_engine().connect_to_voice_channel(Some(guild), channel, ConnectOptions::default());
                connection().mark_reconnection_attempted();
            }
        }))
    });
    Node::Empty
}
