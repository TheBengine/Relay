//! Relay-only functions for the new UI (Fluxer's client in a WebView2
//! window), reached through the `relay.invoke` channel.
//!
//! The pure envelope, catalogue and dispatcher are in
//! `relay_fluxer_bridge::relay_host`. This module holds what needs Relay's
//! own types (`AudioSettings` and friends). The foundation's
//! `fluxer_bridge/relay_only.rs` owns the window and the core and calls into
//! these functions. Inventory: `docs/fluxer-ui/relay-only-features.md`.
//!
//! The egui UI does not use this module; it keeps working as before.

#![allow(dead_code)] // Wired by the relay-web window, which is not built yet.

pub(crate) mod audio;
pub(crate) mod connections;
pub(crate) mod e2ee;
pub(crate) mod panel;
pub(crate) mod video;
