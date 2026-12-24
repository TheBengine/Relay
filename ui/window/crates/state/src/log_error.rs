// SPDX-License-Identifier: AGPL-3.0-or-later

pub(crate) trait LogError<T> {
    /// Logs why it failed and hands it on.
    fn or_log(self, logger: host::log::Logger, what: impl std::fmt::Display) -> Self;
}
impl<T> LogError<T> for Result<T, host::http::Error> {
    fn or_log(self, logger: host::log::Logger, what: impl std::fmt::Display) -> Self {
        if let Err(error) = &self {
            logger.error(format!("{what}: {error:?}"));
        }
        self
    }
}
