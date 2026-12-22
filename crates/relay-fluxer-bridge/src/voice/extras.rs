//! Relay-only parts of the call view: the connection line under the call
//! controls and the whisper / priority speaker state the member menu shows.
//! The words come from Relay's Rust code (`voice_connection::Status`), so the
//! page shows exactly what the egui app says.

use super::HostEvent;
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineQuality {
    Good,
    Fair,
    Poor,
    Unknown,
}

impl LineQuality {
    fn name(self) -> &'static str {
        match self {
            Self::Good => "good",
            Self::Fair => "fair",
            Self::Poor => "poor",
            Self::Unknown => "unknown",
        }
    }
}

/// `{"type":"connection", headline, quality, explanation}` on topic `call`,
/// sent about once a second while a call is up (egui repaints the caption
/// every second too). `explanation` is the hover text.
pub fn connection_event(headline: &str, quality: LineQuality, explanation: &str) -> HostEvent {
    HostEvent::call(json!({
        "type": "connection",
        "headline": headline,
        "quality": quality.name(),
        "explanation": explanation,
    }))
}

/// What the member menu needs to draw Relay's whisper and priority items.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extras {
    /// Whisper is turned on in Voice & video settings.
    pub whisper_enabled: bool,
    /// The hold key as the person set it, for example "F8".
    pub whisper_key: String,
    /// Fluxer user snowflakes the whisper goes to now (empty = no whisper).
    pub whisper_targets: Vec<String>,
    /// Every target can receive the whisper right now.
    pub whisper_ready: bool,
    /// Fluxer user snowflakes marked "Priority speaker" in this call.
    pub priority: Vec<String>,
    pub hardware_screen: bool,
    /// The share picker's starting values: Relay's saved screen options
    /// (`CaptureOptions.application_audio`, `layered_screen`).
    pub share_application_audio: bool,
    pub share_layered: bool,
}

impl Extras {
    /// `{"type":"extras", ...}` on topic `call`. Sent when one of the fields
    /// changes, not on a timer.
    pub fn event(&self) -> HostEvent {
        HostEvent::call(json!({
            "type": "extras",
            "whisper": {
                "enabled": self.whisper_enabled,
                "key": self.whisper_key,
                "targets": self.whisper_targets,
                "ready": self.whisper_ready,
            },
            "priority": self.priority,
            "hardwareScreen": self.hardware_screen,
            "share": {
                "applicationAudio": self.share_application_audio,
                "layered": self.share_layered,
            },
        }))
    }
}

/// Remembers the last extras sent so the wiring only sends a change.
#[derive(Default)]
pub struct ExtrasTracker {
    last: Option<Extras>,
}

impl ExtrasTracker {
    pub fn update(&mut self, now: Extras) -> Option<HostEvent> {
        if self.last.as_ref() == Some(&now) {
            return None;
        }
        let event = now.event();
        self.last = Some(now);
        Some(event)
    }

    /// The page reloaded: send everything again next time.
    pub fn reset(&mut self) {
        self.last = None;
    }
}
