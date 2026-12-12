//! The one `MediaEngine` of `relay-web`, and the preferences it reads.
//!
//! The microphone and speakers can only be opened once, so every area that
//! touches sound (voice's `call.*`, the Relay-only `audio.*`) uses this engine.
//! Preferences are the egui app's `preferences.json`: an area reads and writes
//! single top-level keys, and every other key is kept as it was.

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
    engine: Option<MediaEngine>,
    engine_error: Option<String>,
}

thread_local! {
    static SHARED: RefCell<Option<Shared>> = const { RefCell::new(None) };
}

/// Called once by the bridge with its data folder (the egui app's config folder).
pub(crate) fn open(data_dir: &Path) {
    let path = data_dir.join("preferences.json");
    let prefs = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|value| match value {
            Value::Object(map) => Some(map),
            _ => None,
        })
        .unwrap_or_default();
    SHARED.with(|shared| {
        *shared.borrow_mut() = Some(Shared {
            path,
            prefs,
            engine: None,
            engine_error: None,
        })
    });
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
        shared.prefs.insert(key.to_owned(), value);
        save(&shared.path, &shared.prefs)
    })
    .unwrap_or_else(|| Err("Relay's preferences are not open yet.".into()))
}

fn save(path: &Path, prefs: &Map<String, Value>) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(prefs).map_err(|error| error.to_string())?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    // Write beside it and swap, so a crash never leaves half a file.
    let temporary = path.with_extension("json.relay-web");
    std::fs::write(&temporary, bytes).map_err(|error| error.to_string())?;
    std::fs::rename(&temporary, path).map_err(|error| error.to_string())
}

/// The saved sound settings, as the egui app applies them.
pub(crate) fn audio_settings() -> AudioSettings {
    prefs_get::<AudioSettings>("audio")
        .unwrap_or_default()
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
    if_engine(|engine| {
        engine.configure(settings.clone());
    });
    prefs_set("audio", &settings)
}
