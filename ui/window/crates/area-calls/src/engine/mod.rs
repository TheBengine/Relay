// SPDX-License-Identifier: AGPL-3.0-or-later

//! The call itself. Relay's own voice engine, outside the window, sends and plays the sound; this follows the server and tells both sides.

pub mod connection;
pub mod gateway_error;
pub mod gateway_voice_state;
pub mod gateway_writes;
pub mod local_audio;
pub mod media_engine;
pub mod own_media;
pub mod stream_keys;
pub mod stream_watch;
pub mod voice_channel_connector;
pub mod voice_participant_identity;
pub mod voice_self_join_chime;
