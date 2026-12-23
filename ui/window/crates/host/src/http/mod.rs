// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/transport/RestTransport.ts

//! Requests to the server.
//!
//! ```ignore
//! let sent: Message = http::post(format!("/channels/{channel}/messages")).json(&message).send().await?;
//! http::delete(path).reason(reason).done().await?;
//! ```

mod error;
mod pacing;
mod request;
mod sudo;
mod transport;

pub use crate::abort::Abort;
pub use error::{with_relay_reason, Error, Kind, Refusal};
pub use request::{delete, get, patch, post, put, Method, Request};
pub use sudo::{install_captcha, install_sudo, Later, Sudo};
pub use transport::{answer_with, on_blocked, Blocked, Body, Outgoing, Reply};

pub(crate) use transport::{configure, is_online, Routing};

/// Another account may ask at once.
pub(crate) fn forget_pacing() {
    pacing::clear();
}
