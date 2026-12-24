//! Event sounds (`sounds.*`, row R36) and the push-to-talk key
//! (`audio.ptt_key.*`, row R14) for the hand-built Voice & video tab.
//!
//! The same preferences as the classic window: `audio.event_sounds`,
//! `sounds_enabled` and `sound_volume` inside the saved `audio` settings, the
//! WAV library beside preferences.json (`sound_customization`), and the
//! Windows virtual-key code in `ptt_key`. Imported sounds are decoded in Rust;
//! the page only names the event.

use super::super::{media, Core};
use crate::audio_settings::{AudioCue, AudioSettings};
use crate::sound_customization::{self, EventSounds, ImportedSound, SoundSource};
use relay_fluxer_bridge::relay_host::{ApiError, Dispatcher, Outgoing};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Library {
    /// Custom sounds read from disk once; their samples stay cached here.
    loaded: Option<EventSounds>,
    problem: Option<String>,
    root: Option<PathBuf>,
    /// One WAV chooser at a time: the event it is for and its answer.
    importing: Option<(AudioCue, mpsc::Receiver<Option<Result<ImportedSound, String>>>)>,
    /// The engine got the custom samples once it existed.
    engine_ready: bool,
}

thread_local! {
    static LIBRARY: RefCell<Library> = RefCell::new(Library::default());
}

const GROUPS: &[(&str, &[AudioCue])] = &[
    ("Messages", &[AudioCue::Message]),
    ("Calls", &[AudioCue::Ring, AudioCue::Ringback, AudioCue::CallEnd]),
    ("Voice Channels", &[AudioCue::Join, AudioCue::Leave, AudioCue::Moved]),
    ("Screen Sharing", &[AudioCue::StreamStarted, AudioCue::StreamStopped, AudioCue::ViewerJoin, AudioCue::ViewerLeave]),
    ("Microphone & Headphones", &[AudioCue::Mute, AudioCue::Unmute, AudioCue::Deafen, AudioCue::Undeafen]),
];

pub(super) fn register(d: &mut Dispatcher<Core>) {
    d.register("sounds.get", get)
        .register("sounds.patch", patch)
        .register("sounds.preview", preview)
        .register("sounds.import", import)
        .register("sounds.play", play)
        .register("sounds.stop", stop)
        .register("audio.ptt_key.get", |_, _| Ok(ptt_view(media::ptt_key())))
        .register("audio.ptt_key.set", ptt_set);
}

fn cue_id(cue: AudioCue) -> String {
    serde_json::to_value(cue).ok().and_then(|value| value.as_str().map(str::to_owned)).unwrap_or_default()
}

fn cue_of(params: &Value) -> Result<AudioCue, ApiError> {
    params
        .get("event")
        .cloned()
        .and_then(|value| serde_json::from_value::<AudioCue>(value).ok())
        .ok_or_else(|| ApiError::field("event", "Unknown sound event."))
}

/// The saved settings with custom samples loaded, as the classic window keeps them.
fn hydrated(core: &Core) -> AudioSettings {
    let mut settings = media::audio_settings();
    LIBRARY.with(|library| {
        let mut library = library.borrow_mut();
        let root = library.root.get_or_insert_with(|| sound_customization::library_root(&core.data_dir().join("preferences.json"))).clone();
        if library.loaded.is_none() {
            let mut sounds = settings.event_sounds.clone();
            let warnings = sound_customization::hydrate(&mut sounds, &root);
            library.problem = (!warnings.is_empty()).then(|| warnings.join(" "));
            library.loaded = Some(sounds);
        }
        if let Some(loaded) = &library.loaded {
            settings.event_sounds.merge_loaded(loaded);
        }
    });
    settings
}

/// Save and apply, keeping the loaded samples for the engine.
fn save(settings: AudioSettings) -> Result<(), ApiError> {
    // `settings` carries every selected sample (hydrated, plus a new import).
    LIBRARY.with(|library| library.borrow_mut().loaded = Some(settings.event_sounds.clone()));
    media::apply_audio(settings).map_err(|error| ApiError::failed(error))
}

fn source_id(source: &SoundSource) -> Option<String> {
    match source {
        SoundSource::Default => None,
        SoundSource::BuiltIn { cue } => Some(format!("builtin:{}", cue_id(*cue))),
        SoundSource::Custom { id, .. } => Some(format!("custom:{id}")),
    }
}

fn view(settings: &AudioSettings) -> Value {
    let sounds = &settings.event_sounds;
    let mut library: Vec<Value> = AudioCue::ALL.into_iter().map(|cue| json!({"id": format!("builtin:{}", cue_id(cue)), "name": cue.label()})).collect();
    for cue in AudioCue::ALL {
        if let SoundSource::Custom { id, name } = sounds.get(cue).source {
            let id = format!("custom:{id}");
            if !library.iter().any(|entry| entry["id"] == id.as_str()) {
                library.push(json!({"id": id, "name": name}));
            }
        }
    }
    let groups: Vec<Value> = GROUPS
        .iter()
        .map(|(title, cues)| {
            let events: Vec<Value> = cues
                .iter()
                .map(|cue| {
                    let sound = sounds.get(*cue);
                    json!({
                        "id": cue_id(*cue),
                        "label": cue.label(),
                        "sound": source_id(&sound.source),
                        "default_name": cue.label(),
                        "unavailable": matches!(sound.source, SoundSource::Custom { .. }) && !sounds.is_loaded(&sound.source),
                    })
                })
                .collect();
            json!({"title": title, "events": events})
        })
        .collect();
    let problem = LIBRARY.with(|library| library.borrow().problem.clone());
    json!({
        "enabled": settings.sounds_enabled,
        "volume": settings.sound_volume,
        "groups": groups,
        "library": library,
        "problem": problem,
    })
}

fn get(core: &mut Core, _: &Value) -> Result<Value, ApiError> {
    Ok(view(&hydrated(core)))
}

/// `{enabled?, volume?, events?: {event: library id | null}}`.
fn patch(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let mut settings = hydrated(core);
    if let Some(enabled) = params.get("enabled") {
        settings.sounds_enabled = enabled.as_bool().ok_or_else(|| ApiError::field("enabled", "Expected on or off."))?;
    }
    if let Some(volume) = params.get("volume") {
        let volume = volume.as_f64().filter(|v| v.is_finite()).ok_or_else(|| ApiError::field("volume", "Expected a number."))?;
        settings.sound_volume = volume.clamp(0.0, 1.0) as f32;
    }
    if let Some(events) = params.get("events") {
        let events = events.as_object().ok_or_else(|| ApiError::field("events", "Expected a list of events."))?;
        for (event, chosen) in events {
            let cue = serde_json::from_value::<AudioCue>(json!(event)).map_err(|_| ApiError::field("events", "Unknown sound event."))?;
            let source = match chosen {
                Value::Null => SoundSource::Default,
                Value::String(id) => {
                    if let Some(builtin) = id.strip_prefix("builtin:") {
                        SoundSource::BuiltIn { cue: serde_json::from_value(json!(builtin)).map_err(|_| ApiError::field("events", "Unknown sound."))? }
                    } else {
                        // Only a custom sound already in the library can be chosen.
                        AudioCue::ALL
                            .into_iter()
                            .map(|cue| settings.event_sounds.get(cue).source)
                            .find(|source| source_id(source).as_deref() == Some(id.as_str()))
                            .ok_or_else(|| ApiError::field("events", "That sound is not in Relay's library."))?
                    }
                }
                _ => return Err(ApiError::field("events", "Unknown sound.")),
            };
            settings.event_sounds.get_mut(cue).source = source;
        }
    }
    settings.event_sounds.normalize();
    save(settings.clone())?;
    Ok(view(&settings))
}

fn preview(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let cue = cue_of(params)?;
    let settings = hydrated(core);
    if !settings.sounds_enabled || settings.sound_volume <= 0.0 {
        return Err(ApiError::field("event", "Turn sounds on and raise the volume to hear a preview."));
    }
    media::with_engine(|engine| engine.preview_cue(cue, settings))
        .and_then(|result| result)
        .map_err(|error| ApiError::field("event", error))?;
    Ok(json!({}))
}

/// Opens Relay's WAV chooser for one event; the answer arrives as an `audio`
/// event once the file is copied into the library.
fn import(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let cue = cue_of(params)?;
    hydrated(core);
    let wake = core.repaint_context().clone();
    LIBRARY.with(|library| {
        let mut library = library.borrow_mut();
        if library.importing.is_some() {
            return Err(ApiError::field("event", "A sound chooser is already open."));
        }
        let root = library.root.clone().unwrap_or_default();
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let result = rfd::FileDialog::new()
                .set_title(format!("Choose a sound for {}", cue.label()))
                .set_directory(root.parent().unwrap_or(&root))
                .add_filter("WAV sound (up to 5 seconds)", &["wav"])
                .pick_file()
                .map(|path| sound_customization::import_wav(&root, &path));
            let _ = sender.send(result);
            wake.request_repaint();
        });
        library.importing = Some((cue, receiver));
        Ok(json!({"started": true}))
    })
}

// ---- sounds the page asks for (R36, Fluxer patch 007) ---------------------------

/// The Relay cue for a Fluxer sound. The voice area plays mute, deafen, other
/// people joining or leaving the room, changing rooms and the end of a call
/// from call events, so those stay silent here; Relay has no camera sounds.
fn cue_for(sound: &str) -> Option<AudioCue> {
    match sound {
        "message" | "direct-message" | "same-channel-message" => Some(AudioCue::Message),
        "incoming-ring" => Some(AudioCue::Ring),
        "screen-share-start" => Some(AudioCue::StreamStarted),
        "screen-share-stop" => Some(AudioCue::StreamStopped),
        "viewer-join" => Some(AudioCue::ViewerJoin),
        "viewer-leave" => Some(AudioCue::ViewerLeave),
        _ => None,
    }
}

/// A ring repeats as soon as it has been heard to its end, and at least this
/// far apart, for at most 45 s.
const RING_EVERY: Duration = Duration::from_secs(3);
const RING_LIMIT: Duration = Duration::from_secs(45);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ringing {
    cue: AudioCue,
    started: Instant,
    next: Instant,
}

/// What a ring does now.
#[derive(Debug, PartialEq)]
enum RingStep {
    Wait,
    Play,
    /// It has rung long enough.
    Over,
}

impl Ringing {
    fn new(cue: AudioCue, now: Instant) -> Self {
        Self { cue, started: now, next: now }
    }

    fn step(&mut self, now: Instant, settings: &AudioSettings) -> RingStep {
        if now.saturating_duration_since(self.started) >= RING_LIMIT {
            return RingStep::Over;
        }
        if now < self.next {
            return RingStep::Wait;
        }
        self.next = now + sound_customization::repeat_interval(self.cue, settings, RING_EVERY);
        RingStep::Play
    }
}

thread_local! {
    /// The ring being heard: someone calls us, or we wait for an answer.
    static RINGING: std::cell::Cell<Option<Ringing>> = const { std::cell::Cell::new(None) };
}

fn ring_audio() -> Option<crate::media::CallAlertAudio> {
    media::with_engine(|engine| engine.call_alert_audio()).and_then(|audio| audio).ok().map(crate::media::CallAlertAudio::even_if_deafened)
}

/// Starts a ring unless it already runs. Someone calling us goes before our
/// own call.
fn start_ring(core: &Core, cue: AudioCue) {
    let current = RINGING.with(std::cell::Cell::get);
    if current.is_some_and(|ring| ring.cue == cue || ring.cue == AudioCue::Ring) {
        return;
    }
    if let Some(ring) = current {
        stop_ring(ring.cue);
    }
    RINGING.with(|r| r.set(Some(Ringing::new(cue, Instant::now()))));
    ring_tick(core);
}

/// Silences the ring at once: a call that was answered must not go on ringing
/// for the rest of the recording.
fn stop_ring(cue: AudioCue) {
    if RINGING.with(std::cell::Cell::get).is_some_and(|ring| ring.cue == cue) {
        RINGING.with(|r| r.set(None));
        if let Some(audio) = ring_audio() {
            audio.stop();
        }
    }
}

/// Our own call rings until it is answered, declined or given up (called on
/// every turn by the voice area).
pub(in crate::fluxer_bridge) fn ring_back(core: &Core, calling: bool) {
    if calling {
        start_ring(core, AudioCue::Ringback);
    } else {
        stop_ring(AudioCue::Ringback);
    }
}

fn play(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let sound = params.get("sound").and_then(Value::as_str).ok_or_else(|| ApiError::field("sound", "Which sound?"))?;
    let looping = params.get("loop").and_then(Value::as_bool).unwrap_or(false);
    let Some(cue) = cue_for(sound) else {
        return Ok(json!({ "played": false }));
    };
    if looping && cue == AudioCue::Ring {
        start_ring(core, cue);
        return Ok(json!({ "played": true }));
    }
    // A new engine gets the person's own sounds before its first cue.
    let ready = LIBRARY.with(|library| library.borrow().engine_ready);
    let settings = (!ready).then(|| hydrated(core));
    let played = media::with_engine(|engine| {
        if let Some(settings) = settings {
            engine.configure(settings);
        }
        engine.play_tone(cue)
    });
    if !ready && played.is_ok() {
        LIBRARY.with(|library| library.borrow_mut().engine_ready = true);
    }
    Ok(json!({ "played": played.and_then(|result| result).is_ok() }))
}

fn stop(_: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let sound = params.get("sound").and_then(Value::as_str);
    if sound.is_none() || sound == Some("incoming-ring") {
        stop_ring(AudioCue::Ring);
    }
    Ok(json!({}))
}

fn ring_tick(core: &Core) {
    let Some(mut ring) = RINGING.with(std::cell::Cell::get) else {
        return;
    };
    let now = Instant::now();
    if now < ring.next {
        core.repaint_context().request_repaint_after(ring.next - now);
        return;
    }
    let settings = hydrated(core);
    match ring.step(now, &settings) {
        RingStep::Wait => {}
        RingStep::Play => {
            if let Some(audio) = ring_audio() {
                audio.play(ring.cue, settings);
            }
        }
        // Our own call may wait on in silence; it must not start over.
        RingStep::Over if ring.cue == AudioCue::Ringback => ring.next = now + Duration::from_secs(3600),
        RingStep::Over => {
            RINGING.with(|r| r.set(None));
            return;
        }
    }
    RINGING.with(|r| r.set(Some(ring)));
    core.repaint_context().request_repaint_after(ring.next.saturating_duration_since(now));
}

pub(super) fn tick(core: &mut Core) {
    ring_tick(core);
    // Give an engine that exists the custom samples, once.
    let ready = LIBRARY.with(|library| library.borrow().engine_ready);
    if !ready && media::if_engine(|_| ()).is_some() {
        let settings = hydrated(core);
        media::if_engine(|engine| engine.configure(settings));
        LIBRARY.with(|library| library.borrow_mut().engine_ready = true);
    }
    let answer = LIBRARY.with(|library| {
        let mut library = library.borrow_mut();
        let (cue, receiver) = library.importing.as_ref()?;
        let cue = *cue;
        let answer = match receiver.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        library.importing = None;
        Some((cue, answer))
    });
    let Some((cue, answer)) = answer else { return };
    let problem = match answer {
        None => None,
        Some(Err(error)) => Some(error),
        Some(Ok(imported)) => {
            let mut settings = hydrated(core);
            let source = settings.event_sounds.install(imported);
            settings.event_sounds.get_mut(cue).source = source;
            save(settings).err().map(|error| error.message.clone())
        }
    };
    LIBRARY.with(|library| {
        if let Some(problem) = problem {
            library.borrow_mut().problem = Some(problem);
        }
    });
    crate::fluxer_bridge::relay_only::i18n::deliver(core, &Outgoing::event("audio", Value::Null).to_json());
}

// ---- push-to-talk key -------------------------------------------------------

/// `KeyboardEvent.code` to the Windows virtual-key code the hook listens for.
fn virtual_key(code: &str) -> Option<i32> {
    let fixed = match code {
        "Space" => 0x20,
        "ControlLeft" => 0xA2,
        "ControlRight" => 0xA3,
        "AltLeft" => 0xA4,
        "AltRight" => 0xA5,
        "ShiftLeft" => 0xA0,
        "ShiftRight" => 0xA1,
        "CapsLock" => 0x14,
        "Tab" => 0x09,
        "Backquote" => 0xC0,
        "Insert" => 0x2D,
        "Delete" => 0x2E,
        "Home" => 0x24,
        "End" => 0x23,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "ScrollLock" => 0x91,
        "Pause" => 0x13,
        _ => 0,
    };
    if fixed != 0 {
        return Some(fixed);
    }
    let one = |rest: &str| (rest.len() == 1).then(|| rest.as_bytes()[0]);
    if let Some(letter) = code.strip_prefix("Key").and_then(one).filter(u8::is_ascii_uppercase) {
        return Some(i32::from(letter));
    }
    if let Some(digit) = code.strip_prefix("Digit").and_then(one).filter(u8::is_ascii_digit) {
        return Some(i32::from(digit));
    }
    if let Some(digit) = code.strip_prefix("Numpad").and_then(one).filter(u8::is_ascii_digit) {
        return Some(0x60 + i32::from(digit - b'0'));
    }
    let function = code.strip_prefix('F').and_then(|n| n.parse::<i32>().ok()).filter(|n| (1..=24).contains(n))?;
    Some(0x6F + function)
}

fn key_label(key: i32) -> String {
    match key {
        0x20 => "Space".into(),
        0xA2 => "Left Ctrl".into(),
        0xA3 => "Right Ctrl".into(),
        0xA4 => "Left Alt".into(),
        0xA5 => "Right Alt".into(),
        0xA0 => "Left Shift".into(),
        0xA1 => "Right Shift".into(),
        0x14 => "Caps Lock".into(),
        0x09 => "Tab".into(),
        0xC0 => "`".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x24 => "Home".into(),
        0x23 => "End".into(),
        0x21 => "Page Up".into(),
        0x22 => "Page Down".into(),
        0x91 => "Scroll Lock".into(),
        0x13 => "Pause".into(),
        0x05 => "Mouse button 4".into(),
        0x06 => "Mouse button 5".into(),
        0x30..=0x39 | 0x41..=0x5A => char::from(key as u8).to_string(),
        0x60..=0x69 => format!("Numpad {}", key - 0x60),
        0x70..=0x87 => format!("F{}", key - 0x6F),
        _ => format!("Key {key:#04x}"),
    }
}

fn ptt_view(key: i32) -> Value {
    json!({"label": key_label(key)})
}

fn ptt_set(_: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let code = params.get("code").and_then(Value::as_str).unwrap_or_default();
    let key = virtual_key(code).ok_or_else(|| ApiError::field("code", "Relay can't use that key for push to talk. Choose a letter, number, F-key, Space, Ctrl, Alt or Shift."))?;
    media::prefs_set("ptt_key", &key).map_err(|error| ApiError::failed(error))?;
    media::if_engine(|engine| engine.set_push_to_talk_key(key));
    Ok(ptt_view(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_sounds_map_to_relay_cues_and_leave_the_voice_areas_alone() {
        assert_eq!(cue_for("direct-message"), Some(AudioCue::Message));
        assert_eq!(cue_for("incoming-ring"), Some(AudioCue::Ring));
        for voice in ["mute", "unmute", "deaf", "undeaf", "user-join", "user-leave", "user-move", "voice-disconnect"] {
            assert_eq!(cue_for(voice), None, "{voice} is played from call events");
        }
        assert_eq!(cue_for("camera-on"), None);
        assert_eq!(cue_for("screen-share-start"), Some(AudioCue::StreamStarted));
        assert_eq!(cue_for("screen-share-stop"), Some(AudioCue::StreamStopped));
        assert_eq!(cue_for("viewer-join"), Some(AudioCue::ViewerJoin));
        assert_eq!(cue_for("viewer-leave"), Some(AudioCue::ViewerLeave));
    }

    #[test]
    fn a_ring_is_heard_to_its_end_before_it_repeats_and_gives_up() {
        let settings = AudioSettings::default();
        let start = Instant::now();
        let mut ring = Ringing::new(AudioCue::Ring, start);
        assert_eq!(ring.step(start, &settings), RingStep::Play);
        assert_eq!(ring.step(start + Duration::from_millis(4_800), &settings), RingStep::Wait);
        assert_eq!(ring.step(start + Duration::from_millis(4_950), &settings), RingStep::Play);
        assert_eq!(ring.step(start + RING_LIMIT, &settings), RingStep::Over);
    }

    #[test]
    fn browser_key_codes_become_the_keys_the_hook_listens_for() {
        assert_eq!(virtual_key("AltLeft"), Some(0xA4));
        assert_eq!(virtual_key("KeyV"), Some(0x56));
        assert_eq!(virtual_key("Digit7"), Some(0x37));
        assert_eq!(virtual_key("F13"), Some(0x7C));
        assert_eq!(virtual_key("Numpad3"), Some(0x63));
        assert_eq!(virtual_key("Escape"), None);
        assert_eq!(virtual_key("Keyv"), None);
        assert_eq!(key_label(0xA4), "Left Alt");
        assert_eq!(key_label(0x56), "V");
        assert_eq!(key_label(0x7C), "F13");
    }

    #[test]
    fn every_event_appears_once_with_built_ins_in_the_library() {
        let shown = view(&AudioSettings::default());
        let events: usize = shown["groups"].as_array().unwrap().iter().map(|g| g["events"].as_array().unwrap().len()).sum();
        assert_eq!(events, AudioCue::ALL.len());
        assert_eq!(shown["library"].as_array().unwrap().len(), AudioCue::ALL.len());
        assert!(shown["groups"][0]["events"][0]["sound"].is_null());
    }
}
