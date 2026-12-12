// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Relay-only channel between the new UI and Relay's Rust core.
//!
//! Functions only Relay has (encryption devices, the voice chain, hosting,
//! history transfer and so on) have no Fluxer route, so the page reaches them
//! through one IPC operation instead of Fluxer's REST or gateway:
//!
//! * The page posts `{"op":"relay.invoke","id":7,"method":"audio.settings.get","params":{}}`.
//! * The core answers with `window.__relayHost.deliver({...})`: a `result` for
//!   that id, or an `event` for a topic the page listens to.
//!
//! This module holds the parts that do not depend on Windows, egui or the
//! network: the envelope, the method catalogue, the dispatcher and a strict
//! JSON merge patch for settings. The handlers that touch Relay's state live
//! in `relay-client` (`fluxer_bridge/relay_only.rs`) and register here.
//! Keys, session secrets and decrypted key material never go through this
//! channel. The full list of methods is `docs/fluxer-ui/relay-channel.md`.

pub mod dispatch;
pub mod envelope;
pub mod merge;
pub mod methods;

pub use dispatch::{Dispatcher, Handler};
pub use envelope::{ApiError, ErrorCode, Invoke, Outgoing};
pub use methods::{Method, MethodKind, Owner, METHODS, TOPICS};
