// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/state/RelaySounds.ts

//! Relay's core plays the window's sounds, on the output device of its sound settings.

use host::relay;
use serde_json::{json, Value};

fn call(method: &'static str, params: Value) {
    if !relay::is_connected() {
        return;
    }
    view::spawn(async move { drop(relay::invoke::<Value>(method, &params).await) });
}

pub fn play(sound: &str, looped: bool) {
    call("sounds.play", json!({"sound": sound, "loop": looped}));
}

/// `None` stops every looping sound.
pub fn stop(sound: Option<&str>) {
    call("sounds.stop", json!({"sound": sound}));
}
