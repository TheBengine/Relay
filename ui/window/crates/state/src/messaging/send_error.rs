// SPDX-License-Identifier: AGPL-3.0-or-later

use base::constants::api_error_codes::api_error_codes;
use base::Str;
use host::http::{Error, Kind};
use std::fmt;

/// Why a message or a file did not reach the server.
#[derive(Clone, PartialEq)]
pub enum SendError {
    Http(Error),
    /// Given up here (`AbortError`).
    Aborted,
    /// It was written by an account that is not signed in any more.
    AccountChanged,
    /// `PresignedUploadFallbackUnavailableError`
    PresignedUploadFallbackUnavailable,
    /// `PartStalledError`
    PartStalled,
    Other(Str),
}

impl From<Error> for SendError {
    fn from(error: Error) -> Self {
        Self::Http(error)
    }
}

impl SendError {
    pub fn is_abort_error(&self) -> bool {
        match self {
            Self::Http(error) => error.is_aborted(),
            Self::Aborted | Self::AccountChanged => true,
            _ => false,
        }
    }
    pub fn is_account_transition(&self) -> bool {
        match self {
            Self::Http(error) => error.kind == Kind::AccountChanged,
            other => *other == Self::AccountChanged,
        }
    }
    /// `error instanceof HttpError`: the server did answer.
    pub fn http(&self) -> Option<&Error> {
        match self {
            Self::Http(error) if error.kind == Kind::Refused => Some(error),
            _ => None,
        }
    }
    pub fn has_code(&self, code: &str) -> bool {
        self.http().is_some_and(|error| error.has_code(code))
    }
    /// Relay says why it did not take a file. Sending it again with the message would only end the same way.
    pub(crate) fn is_refused_by_relay(&self) -> bool {
        self.http().and_then(|error| error.code.as_ref()).is_some_and(|code| code.starts_with("RELAY_"))
    }
    pub(crate) fn no_answer(&self) -> bool {
        matches!(self, Self::Http(error) if matches!(error.kind, Kind::Network | Kind::Timeout | Kind::NoServer))
    }
    pub(crate) fn is_slowmode_error(&self) -> bool {
        self.has_code(api_error_codes::SLOWMODE_RATE_LIMITED) && self.http().is_some_and(|error| matches!(error.status, 400 | 429))
    }
    pub(crate) fn is_rate_limit_error(&self) -> bool {
        self.http().is_some_and(|error| error.status == 429) && !self.is_slowmode_error()
    }
    pub(crate) fn is_presigned_upload_endpoint_unreachable(&self) -> bool {
        self.no_answer() || self.http().is_some_and(|error| error.status >= 500)
    }
}

impl fmt::Display for SendError {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(error) => fmt::Display::fmt(error, to),
            Self::Aborted => to.write_str("Upload aborted"),
            Self::AccountChanged => to.write_str("Aborted by an account transition"),
            Self::PresignedUploadFallbackUnavailable => {
                to.write_str("Presigned attachment upload request failed and multipart fallback is unavailable")
            }
            Self::PartStalled => to.write_str("Upload part made no progress"),
            Self::Other(text) => to.write_str(text),
        }
    }
}
impl fmt::Debug for SendError {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, to)
    }
}
