//! Messaging: sending, reading and changing messages through Relay's core.
//!
//! The map of every Fluxer call to Relay's commands is
//! `docs/fluxer-ui/messaging-map.md`. This module is the pure half: Relay
//! types and Fluxer JSON in, Fluxer JSON, gateway events and plans out. The
//! half that sends `network::Command`s lives in
//! `crates/relay-client/src/fluxer_bridge/messaging.rs`.
pub mod events;
pub mod media;
pub mod mentions;
pub mod message;
pub mod multipart;
pub mod polls;
pub mod routes;
pub mod threads;
pub mod voice;
