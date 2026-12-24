// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/AppLogger.ts

//! `static LOG: Logger = Logger::new("Messages");` then `LOG.warn(format!("..."))`.

use std::fmt::Display;

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

#[derive(Clone, Copy)]
pub struct Logger(&'static str);

impl Logger {
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }
    pub fn debug(&self, text: impl Display) {
        self.log(Level::Debug, &text);
    }
    pub fn info(&self, text: impl Display) {
        self.log(Level::Info, &text);
    }
    pub fn warn(&self, text: impl Display) {
        self.log(Level::Warn, &text);
    }
    pub fn error(&self, text: impl Display) {
        self.log(Level::Error, &text);
    }
    /// What went wrong with a request. A cancelled one and a 404 are not worth more than a debug line.
    pub fn failed(&self, what: &str, error: &crate::http::Error) {
        let level = if error.is_aborted() || error.status == 404 { Level::Debug } else { Level::Error };
        self.log(level, &format_args!("{what}: {error}"));
    }

    fn log(&self, level: Level, text: &dyn Display) {
        if level == Level::Debug && !debug_wanted() {
            return;
        }
        let Self(name) = self;
        if cfg!(not(target_arch = "wasm32")) {
            return; // Only unit tests run outside the browser, and there is no console.
        }
        let now = js_sys::Date::new_0();
        let prefix = format!("%c[{:02}:{:02}:{:02}] [{name}] [{level:?}]", now.get_hours(), now.get_minutes(), now.get_seconds());
        let (color, print): (_, fn(&_, &_, &_)) = match level {
            Level::Debug => ("#17a2b8", web_sys::console::debug_3),
            Level::Info => ("#28a745", web_sys::console::info_3),
            Level::Warn => ("#ffc107", web_sys::console::warn_3),
            Level::Error => ("#dc3545", web_sys::console::error_3),
        };
        print(&prefix.into(), &format!("color:{color};font-weight:normal").into(), &text.to_string().into());
    }
}

fn debug_wanted() -> bool {
    crate::storage::app().get("debugLoggingEnabled").as_deref() == Some("true")
}
