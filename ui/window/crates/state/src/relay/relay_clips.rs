// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/messaging/RelayClips.ts

//! Voice messages, recorded by Relay's core: the page has no microphone. The take comes back as Ogg Opus for
//! the review; sending cuts, encodes and encrypts it in the core.

use base::{Id, Str};
use host::listeners::Subscription;
use host::relay::{self, RelayError};
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};

pub const MIME_TYPE: &str = "audio/ogg; codecs=opus";

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Take {
    /// An address of this window.
    pub url: Str,
    pub duration_ms: f64,
}

thread_local! {
    static LEVEL: Cell<f64> = const { Cell::new(0.0) };
    static LEVELS: RefCell<Option<Subscription>> = const { RefCell::new(None) };
}

fn stop_levels() {
    drop(LEVELS.with(RefCell::take));
}

/// Records on the microphone chosen in Relay's sound settings; refused when none can be opened.
pub async fn start() -> Result<(), RelayError> {
    LEVEL.set(0.0);
    let levels = relay::on_topic("clips", |value| {
        if let Some(level) = value.get("level").and_then(Value::as_f64).filter(|level| level.is_finite()) {
            LEVEL.set(level.clamp(0.0, 1.0));
        }
    });
    drop(LEVELS.with(|kept| kept.replace(Some(levels))));
    let answer = relay::invoke::<Value>("clips.start", &()).await;
    if answer.is_err() {
        stop_levels();
    }
    answer.map(drop)
}

pub async fn stop() -> Result<Take, RelayError> {
    stop_levels();
    relay::invoke("clips.stop", &()).await
}

/// The input level while recording, 0 to 1.
pub fn level() -> f64 {
    LEVEL.get()
}

/// Sends the part between these seconds of the last take.
pub async fn send(channel: Id, start: f64, end: f64) -> Result<(), RelayError> {
    let ms = |seconds: f64| (seconds * 1000.0).round() as i64;
    let params = json!({"channel_id": channel, "start_ms": ms(start), "end_ms": ms(end)});
    relay::invoke::<Value>("clips.send", &params).await.map(drop)
}

/// Drops the last take, if any.
pub fn discard() {
    stop_levels();
    view::spawn(async { drop(relay::invoke::<Value>("clips.discard", &()).await) });
}
