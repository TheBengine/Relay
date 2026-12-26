//! How Relay's core asks the Android app for something only the app can do:
//! the clipboard, a file picker, a notification. The app gives the way in at
//! start; a test or a tool without the app gets no answer.
use serde_json::Value;
use std::sync::OnceLock;

type Ask = dyn Fn(&str, &Value) -> Option<Value> + Send + Sync;
static APP: OnceLock<Box<Ask>> = OnceLock::new();

/// Called once, before the core starts.
pub fn connect(ask: impl Fn(&str, &Value) -> Option<Value> + Send + Sync + 'static) {
    let _ = APP.set(Box::new(ask));
}

/// Waits for the app's answer. `None`: the app has none, or the person said no.
pub fn ask(what: &str, with: Value) -> Option<Value> {
    APP.get().and_then(|app| app(what, &with)).filter(|answer| !answer.is_null())
}
