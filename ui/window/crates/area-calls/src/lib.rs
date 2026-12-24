// SPDX-License-Identifier: AGPL-3.0-or-later

//! P14: call view, connection panel and call state.

mod alerts;
mod control_menus;
mod commands;
mod components;
mod engine;
mod events;
mod hooks;
mod menus;
mod participants_list;
mod relay;
mod slots;
mod state;
mod texts;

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
