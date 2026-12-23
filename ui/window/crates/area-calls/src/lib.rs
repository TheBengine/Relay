// SPDX-License-Identifier: AGPL-3.0-or-later

//! P14: call view, connection panel and call state.

pub mod alerts;
mod awaiting;
pub mod commands;
pub mod components;
pub mod engine;
mod events;
pub mod hooks;
mod menus;
pub mod participants_list;
pub mod relay;
mod slots;
pub mod state;
pub mod texts;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    slots::fill();
    events::start();
    state::voice_call_layout::start();
    state::compact_voice_call_height::start();
    state::voice_prompts::start();
    state::pip::start();
    engine::media_engine::start();
    relay::participant_volume_sync::start();
}
