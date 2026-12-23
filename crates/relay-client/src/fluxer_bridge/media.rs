//! The one `MediaEngine` of `relay-web`, and the preferences it reads.
//!
//! The microphone and speakers can only be opened once, so every area that
//! touches sound (voice's `call.*`, the Relay-only `audio.*`) uses this engine.
//! Preferences are the egui app's `preferences.json`: an area reads and writes
//! single top-level keys, and every other key is kept as it was. The file is
//! read and written protected, like the egui app does (`preferences_file`).

use crate::audio_settings::AudioSettings;
use crate::media::MediaEngine;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// egui `default_ptt_key`: left Alt.
const DEFAULT_PTT_KEY: i32 = 0xA4;

struct Shared {
    path: PathBuf,
    prefs: Map<String, Value>,
    /// Why the file could not be read. Nothing is written over it then, so
    /// the person's settings are never replaced by an almost empty file.
    unreadable: Option<String>,
    engine: Option<MediaEngine>,
    engine_error: Option<String>,
}

thread_local! {
    static SHARED: RefCell<Option<Shared>> = const { RefCell::new(None) };
}

/// Called once by the bridge with its data folder (the egui app's config folder).
pub(crate) fn open(data_dir: &Path) {
    let path = data_dir.join("preferences.json");
    let (mut prefs, unreadable) = match crate::preferences_file::read(&path) {
        Ok(prefs) => (prefs.unwrap_or_default(), None),
        Err(error) => (Map::new(), Some(error)),
    };
    if unreadable.is_none() && leave_first_voice_timing(&mut prefs) {
        // Tried again at the next start if it cannot be saved now.
        let _ = crate::preferences_file::write(&path, &prefs);
    }
    SHARED.with(|shared| {
        *shared.borrow_mut() = Some(Shared {
            path,
            prefs,
            unreadable,
            engine: None,
            engine_error: None,
        })
    });
}

/// Set once a profile's voice timing was looked at, so that a person who then
/// chooses the same values keeps them.
const VOICE_TIMING_CHECKED: &str = "voice_timing_checked";

/// Once per profile: `AudioSettings::leave_first_timing`. True if it changed.
fn leave_first_voice_timing(prefs: &mut Map<String, Value>) -> bool {
    if prefs.insert(VOICE_TIMING_CHECKED.into(), true.into()) == Some(Value::Bool(true)) {
        return false;
    }
    let saved = prefs.get("audio").and_then(|audio| serde_json::from_value::<AudioSettings>(audio.clone()).ok());
    let Some(mut settings) = saved else { return false };
    if !settings.leave_first_timing() {
        return false;
    }
    match serde_json::to_value(settings) {
        Ok(audio) => prefs.insert("audio".into(), audio).is_some(),
        Err(_) => false,
    }
}

fn with_shared<R>(run: impl FnOnce(&mut Shared) -> R) -> Option<R> {
    SHARED.with(|shared| shared.borrow_mut().as_mut().map(run))
}

/// One preference, or `None` when it is missing or no longer parses.
pub(crate) fn prefs_get<T: DeserializeOwned>(key: &str) -> Option<T> {
    with_shared(|shared| {
        shared
            .prefs
            .get(key)
            .and_then(|value| serde_json::from_value(value.clone()).ok())
    })
    .flatten()
}

/// Write one preference and save the file. Other keys stay as they were.
pub(crate) fn prefs_set<T: Serialize>(key: &str, value: &T) -> Result<(), String> {
    let value = serde_json::to_value(value).map_err(|error| error.to_string())?;
    with_shared(|shared| {
        if let Some(error) = &shared.unreadable {
            return Err(error.clone());
        }
        let previous = shared.prefs.insert(key.to_owned(), value);
        if let Err(error) = crate::preferences_file::write(&shared.path, &shared.prefs) {
            if let Some(previous) = previous {
                shared.prefs.insert(key.to_owned(), previous);
            } else {
                shared.prefs.remove(key);
            }
            return Err(error);
        }
        Ok(())
    })
    .unwrap_or_else(|| Err("Relay's preferences are not open yet.".into()))
}

/// The saved sound settings, as the egui app applies them.
pub(crate) fn audio_settings() -> AudioSettings {
    prefs_get::<AudioSettings>("audio")
        .unwrap_or_else(AudioSettings::new_profile)
        .normalized()
}

pub(crate) fn ptt_key() -> i32 {
    prefs_get::<i32>("ptt_key").unwrap_or(DEFAULT_PTT_KEY)
}

/// Run with the engine, creating and configuring it on first use. `Err` is
/// Relay's own reason the engine cannot start (no audio system).
pub(crate) fn with_engine<R>(run: impl FnOnce(&mut MediaEngine) -> R) -> Result<R, String> {
    let settings = audio_settings();
    let key = ptt_key();
    with_shared(|shared| {
        if shared.engine.is_none() && shared.engine_error.is_none() {
            match MediaEngine::new() {
                Ok(mut engine) => {
                    engine.configure(settings);
                    engine.set_push_to_talk_key(key);
                    shared.engine = Some(engine);
                }
                Err(error) => shared.engine_error = Some(error),
            }
        }
        match (&mut shared.engine, &shared.engine_error) {
            (Some(engine), _) => Ok(run(engine)),
            (None, Some(error)) => Err(error.clone()),
            (None, None) => Err("Relay could not open its sound engine.".into()),
        }
    })
    .unwrap_or_else(|| Err("Relay's preferences are not open yet.".into()))
}

/// Run only if the engine exists already (never opens devices).
pub(crate) fn if_engine<R>(run: impl FnOnce(&mut MediaEngine) -> R) -> Option<R> {
    with_shared(|shared| shared.engine.as_mut().map(run)).flatten()
}

/// Apply and save new sound settings (`audio.*` and the device menus).
pub(crate) fn apply_audio(settings: AudioSettings) -> Result<(), String> {
    let settings = settings.normalized();
    prefs_set("audio", &settings)?;
    if_engine(|engine| {
        if engine.configure(settings.clone()) {
            engine.reopen_voice_devices()?;
            engine.reopen_microphone_preview(&settings)?;
        }
        Ok(())
    }).unwrap_or(Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_settings::LatencyMode;

    #[test]
    fn the_first_voice_timing_is_replaced_once_and_can_be_chosen_again() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("preferences.json");
        let mut first = AudioSettings::new_profile();
        first.set_packet_samples(120);
        first.set_latency_mode(LatencyMode::LowLatency);
        let mut prefs = Map::new();
        prefs.insert("audio".into(), serde_json::to_value(&first).unwrap());
        prefs.insert("ptt_key".into(), 65.into());
        crate::preferences_file::write(&path, &prefs).unwrap();

        open(folder.path());
        assert_eq!(audio_settings(), AudioSettings::new_profile());
        assert_eq!(ptt_key(), 65);
        // Saved, so also after a restart.
        open(folder.path());
        assert_eq!(audio_settings(), AudioSettings::new_profile());
        // The person's own choice from now on.
        prefs_set("audio", &first).unwrap();
        open(folder.path());
        assert_eq!(audio_settings(), first);
    }
}
