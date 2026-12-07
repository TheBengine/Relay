//! Streamer mode: hide details that should not end up on a stream.
//!
//! While it is on, Relay hides server addresses and invitation details and
//! keeps Windows notifications free of names and message text. It can follow
//! known streaming programs, so it turns itself on when OBS or a similar app
//! starts and off again when it closes.

use serde::{Deserialize, Serialize};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    On,
    /// On while a known streaming program runs.
    Automatic,
    #[default]
    #[serde(other)]
    Off,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub mode: Mode,
    pub hide_addresses: bool,
    pub hide_notification_content: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Off,
            hide_addresses: true,
            hide_notification_content: true,
        }
    }
}

/// Executable names of broadcasting programs, compared without case.
const STREAMING_PROGRAMS: &[&str] = &[
    "obs64.exe",
    "obs32.exe",
    "obs.exe",
    "streamlabs obs.exe",
    "streamlabs desktop.exe",
    "xsplit.core.exe",
    "xsplit.broadcaster.exe",
    "twitchstudio.exe",
    "meld studio.exe",
    "prismlivestudio.exe",
    "vmix64.exe",
    "vmix.exe",
];

const SAMPLE_EVERY: Duration = Duration::from_secs(5);

/// The streaming program found among `names`, if any.
pub fn streaming_program<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<&'static str> {
    names.into_iter().find_map(|name| {
        STREAMING_PROGRAMS
            .iter()
            .copied()
            .find(|known| known.eq_ignore_ascii_case(name))
    })
}

#[derive(Default)]
pub struct State {
    detected: Option<&'static str>,
    sampled_at: Option<Instant>,
    sampling: Option<mpsc::Receiver<Option<&'static str>>>,
}

impl State {
    /// Call every frame. Looks at running programs off the UI thread, only in
    /// automatic mode, and never keeps the list.
    pub fn tick(&mut self, settings: &Settings, now: Instant) {
        if settings.mode != Mode::Automatic {
            self.sampling = None;
            self.sampled_at = None;
            self.detected = None;
            return;
        }
        if let Some(receiver) = &self.sampling {
            match receiver.try_recv() {
                Ok(found) => {
                    self.detected = found;
                    self.sampling = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => self.sampling = None,
            }
        }
        if self.sampling.is_none()
            && self
                .sampled_at
                .is_none_or(|at| now.saturating_duration_since(at) >= SAMPLE_EVERY)
        {
            let (sender, receiver) = mpsc::channel();
            self.sampled_at = Some(now);
            self.sampling = Some(receiver);
            std::thread::spawn(move || {
                let names = crate::game_activity::running_names();
                let _ = sender.send(streaming_program(names.iter().map(String::as_str)));
            });
        }
    }

    pub fn active(&self, settings: &Settings) -> bool {
        match settings.mode {
            Mode::Off => false,
            Mode::On => true,
            Mode::Automatic => self.detected.is_some(),
        }
    }

    /// The program that turned streamer mode on automatically.
    pub fn detected(&self) -> Option<&'static str> {
        self.detected
    }

    #[cfg(test)]
    pub fn set_detected(&mut self, program: Option<&'static str>) {
        self.detected = program;
    }
}

/// What replaces a hidden address or invitation.
pub fn masked() -> &'static str {
    crate::i18n::tr("streamer-hidden")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_programs_are_found_without_case() {
        assert_eq!(streaming_program(["explorer.exe", "OBS64.EXE"]), Some("obs64.exe"));
        assert_eq!(
            streaming_program(["Streamlabs OBS.exe"]),
            Some("streamlabs obs.exe")
        );
        assert_eq!(streaming_program(["obs64.exe.bak", "notepad.exe"]), None);
        assert_eq!(streaming_program([]), None);
    }

    #[test]
    fn modes_decide_whether_it_is_active() {
        let mut settings = Settings::default();
        let mut state = State::default();
        assert!(!state.active(&settings));
        settings.mode = Mode::On;
        assert!(state.active(&settings));
        settings.mode = Mode::Automatic;
        assert!(!state.active(&settings));
        state.set_detected(Some("obs64.exe"));
        assert!(state.active(&settings));
        // Leaving automatic mode forgets what was found.
        settings.mode = Mode::Off;
        state.tick(&settings, Instant::now());
        assert_eq!(state.detected(), None);
    }

    #[test]
    fn saved_settings_survive_unknown_values() {
        let saved: Settings = serde_json::from_str(r#"{"mode":"later"}"#).unwrap();
        assert_eq!(saved.mode, Mode::Off);
        assert!(saved.hide_addresses && saved.hide_notification_content);
    }
}
