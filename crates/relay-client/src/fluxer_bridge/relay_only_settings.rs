//! The Relay-only settings that live on this PC: voice settings (`audio.*`),
//! camera and screen share (`video.*`), guided sound setup and the connection
//! method. They use the one sound engine and the preferences file of
//! `relay-web` through `super::media`, so nothing opens the microphone twice
//! and no other area's preferences are touched.

use super::super::{media, Core};
use crate::capture::CaptureOptions;
use crate::relay_web::audio::{self, AudioDraft};
use crate::relay_web::{connections, video};
use crate::route_choice::{Capabilities, ConnectionPrefs};
use relay_fluxer_bridge::relay_host::{ApiError, Dispatcher, ErrorCode};
use serde_json::{json, Value};
use std::cell::RefCell;

#[derive(Default)]
struct Settings {
    /// The voice settings page's draft; made from the saved settings on
    /// first use and kept until saved or discarded, like the egui page.
    draft: Option<AudioDraft>,
    /// Listen to Myself is running.
    listening: bool,
}

thread_local! {
    static SETTINGS: RefCell<Settings> = RefCell::new(Settings::default());
}

pub(super) fn register(d: &mut Dispatcher<Core>) {
    d.register("audio.catalog", audio_catalog)
        .register("audio.settings.get", |_, _| with_draft(|_| Ok(())))
        .register("audio.settings.patch", |_, params| with_draft(|draft| draft.patch(params)))
        .register("audio.settings.discard", |_, _| with_draft(|draft| {
            draft.discard();
            Ok(())
        }))
        .register("audio.settings.reset", |_, _| with_draft(|draft| {
            draft.reset();
            Ok(())
        }))
        .register("audio.chain.preset", |_, params| with_draft(|draft| draft.chain_preset(params)))
        .register("audio.settings.save", audio_save)
        .register("audio.quick.patch", audio_quick)
        .register("audio.level", |_, _| Ok(json!(media::if_engine(|engine| engine.call_level()).unwrap_or(0.0))))
        .register("audio.listen.start", listen_start)
        .register("audio.listen.stop", listen_stop)
        .register("audio.live", |_, _| Ok(live()))
        .register("audio.setup.get", |_, _| {
            Ok(json!({ "offered": media::prefs_get::<bool>("audio_setup_offered").unwrap_or(false) }))
        })
        .register("audio.setup.done", |_, _| {
            media::prefs_set("audio_setup_offered", &true).map_err(ApiError::failed)?;
            Ok(json!({ "offered": true }))
        })
        .register("video.settings.get", |_, _| {
            let (camera, screen) = capture_options();
            Ok(video::get(&camera, &screen))
        })
        .register("video.settings.patch", video_patch)
        .register("connection.get", |_, _| Ok(connections::get(&connection_prefs(), Capabilities::current())))
        .register("connection.patch", connection_patch)
        .register("lan.profile.get", lan_get)
        .register("lan.profile.set", lan_set);
}

/// Saved settings with the draft and the delay estimate; every audio call
/// answers with this, after `change` ran on the draft. A refused change
/// leaves the draft as it was (the adapter checks before writing).
fn with_draft(change: impl FnOnce(&mut AudioDraft) -> Result<(), ApiError>) -> Result<Value, ApiError> {
    SETTINGS.with(|settings| {
        let mut settings = settings.borrow_mut();
        let draft = settings.draft.get_or_insert_with(|| AudioDraft::new(media::audio_settings()));
        change(draft)?;
        let snapshot = draft.snapshot(output_period());
        if settings.listening {
            // What you change is heard right away in Listen to Myself, as in egui.
            let draft = settings.draft.as_ref().map(|d| d.draft.clone()).unwrap_or_default();
            let failed = media::if_engine(|engine| engine.update_microphone_preview(&draft).err()).flatten();
            if let Some(error) = failed {
                settings.listening = false;
                return Err(ApiError::failed(format!("Microphone preview: {error}")));
            }
        }
        Ok(snapshot)
    })
}

/// The measured output period of the running preview, which makes the
/// delay estimate exact (the egui page uses the same).
fn output_period() -> Option<f32> {
    media::if_engine(|engine| engine.microphone_preview_meter().and_then(|(_, _, output, _)| output)).flatten()
}

fn audio_catalog(_: &mut Core, _: &Value) -> Result<Value, ApiError> {
    let samples = SETTINGS.with(|settings| {
        settings
            .borrow()
            .draft
            .as_ref()
            .map(|draft| draft.draft.packet_samples())
            .unwrap_or_else(|| media::audio_settings().packet_samples())
    });
    Ok(audio::catalog(samples))
}

/// A quick-menu choice must survive the next Save in an already open editor.
pub(in crate::fluxer_bridge) fn device_selected(core: &mut Core, input: bool) {
    let saved = media::audio_settings();
    SETTINGS.with(|state| {
        if let Some(editor) = state.borrow_mut().draft.as_mut() {
            if input {
                editor.saved.input_device = saved.input_device.clone();
                editor.draft.input_device = saved.input_device;
            } else {
                editor.saved.output_device = saved.output_device.clone();
                editor.draft.output_device = saved.output_device;
            }
        }
    });
    super::push(core, "audio");
}

fn audio_save(_: &mut Core, _: &Value) -> Result<Value, ApiError> {
    let saved = SETTINGS.with(|settings| {
        let mut settings = settings.borrow_mut();
        let draft = settings.draft.get_or_insert_with(|| AudioDraft::new(media::audio_settings()));
        draft.save()
    });
    media::apply_audio(saved).map_err(|error| ApiError::failed(format!("Could not save voice settings: {error}")))?;
    with_draft(|_| Ok(()))
}

/// The menus of a call: used and saved at once, without a "Save changes".
fn audio_quick(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let saved = SETTINGS.with(|settings| {
        let mut settings = settings.borrow_mut();
        settings.draft.get_or_insert_with(|| AudioDraft::new(media::audio_settings())).patch_saved(params)
    })?;
    media::apply_audio(saved).map_err(|error| ApiError::failed(format!("Could not save voice settings: {error}")))?;
    super::push(core, "audio");
    with_draft(|_| Ok(()))
}

fn in_call() -> bool {
    media::if_engine(|engine| engine.is_active() || engine.is_starting()).unwrap_or(false)
}

fn listen_start(_: &mut Core, _: &Value) -> Result<Value, ApiError> {
    if in_call() {
        return Err(ApiError::new(ErrorCode::Busy, "Leave the current call to test here."));
    }
    let draft = SETTINGS.with(|settings| {
        let mut settings = settings.borrow_mut();
        settings
            .draft
            .get_or_insert_with(|| AudioDraft::new(media::audio_settings()))
            .draft
            .clone()
    });
    let ptt = media::ptt_key();
    media::with_engine(|engine| {
        engine.set_push_to_talk_key(ptt);
        engine.preview_microphone(draft)
    })
    .and_then(|started| started)
    .map_err(|error| ApiError::failed(format!("Microphone preview: {error}")))?;
    SETTINGS.with(|settings| settings.borrow_mut().listening = true);
    Ok(json!({ "listening": true }))
}

fn listen_stop(_: &mut Core, _: &Value) -> Result<Value, ApiError> {
    media::if_engine(|engine| engine.stop_microphone_test());
    SETTINGS.with(|settings| settings.borrow_mut().listening = false);
    Ok(json!({ "listening": false }))
}

/// The page asks for this several times a second while it is open; without a
/// call or Listen to Myself there is nothing to read.
fn live() -> Value {
    SETTINGS.with(|settings| {
        let mut settings = settings.borrow_mut();
        let read = media::if_engine(|engine| {
            // A call that starts ends Listen to Myself.
            (engine.is_microphone_test_active(), engine.voice_gate_meter(), engine.voice_chain_meters())
        });
        let (testing, gate, chain) = read.unwrap_or((false, None, None));
        settings.listening &= testing;
        let used = match settings.draft.as_ref().filter(|_| settings.listening) {
            Some(editor) => editor.draft.transmission,
            None => media::audio_settings().transmission,
        };
        audio::live(settings.listening, used, gate, chain)
    })
}

fn capture_options() -> (CaptureOptions, CaptureOptions) {
    (
        media::prefs_get::<CaptureOptions>("camera_options").unwrap_or_default(),
        media::prefs_get::<CaptureOptions>("screen_options").unwrap_or_default(),
    )
}

fn video_patch(_: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let (mut camera, mut screen) = capture_options();
    video::patch(&mut camera, &mut screen, params)?;
    media::prefs_set("camera_options", &camera).map_err(ApiError::failed)?;
    media::prefs_set("screen_options", &screen).map_err(ApiError::failed)?;
    Ok(video::get(&camera, &screen))
}

fn connection_prefs() -> ConnectionPrefs {
    media::prefs_get::<ConnectionPrefs>("connection").unwrap_or_default()
}

fn connection_patch(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let mut prefs = connection_prefs();
    let capabilities = Capabilities::current();
    if connections::patch(&mut prefs, capabilities, params)? {
        media::prefs_set("connection", &prefs).map_err(ApiError::failed)?;
        crate::service_route::set_mode(prefs.mode);
        super::push(core, "connection");
    }
    Ok(connections::get(&prefs, capabilities))
}

// ---- LAN voice profile (R34) ----------------------------------------------------

use crate::lan_profile;

fn lan_view(core: &Core) -> Value {
    let settings = media::audio_settings();
    let saved: Option<lan_profile::Saved> = media::prefs_get("lan_profile");
    let on = lan_profile::is_on(&settings, &saved);
    let url = super::selected(core, None).map(|(_, url)| url.to_owned()).unwrap_or_default();
    json!({
        "on": on,
        // Turned on, then a voice value changed by hand: egui shows "partly".
        "partly": saved.is_some() && !on,
        "suggested": !url.is_empty() && lan_profile::suggest(&url),
    })
}

fn lan_get(core: &mut Core, _: &Value) -> Result<Value, ApiError> {
    Ok(lan_view(core))
}

/// Same as egui's `set_lan_profile`: turning on remembers the voice values
/// once; turning off restores them. The change is saved and applied, and an
/// open voice settings draft starts again from the new saved settings.
fn lan_set(core: &mut Core, params: &Value) -> Result<Value, ApiError> {
    let on = relay_fluxer_bridge::relay_host::dispatch::param_bool(params, "on")?;
    let mut settings = media::audio_settings();
    let mut saved: Option<lan_profile::Saved> = media::prefs_get("lan_profile");
    if on {
        lan_profile::turn_on(&mut settings, &mut saved);
    } else if !lan_profile::turn_off(&mut settings, &mut saved) {
        return Ok(lan_view(core));
    }
    media::prefs_set("lan_profile", &saved).map_err(ApiError::failed)?;
    media::apply_audio(settings).map_err(ApiError::failed)?;
    SETTINGS.with(|state| state.borrow_mut().draft = None);
    super::push(core, "audio");
    Ok(lan_view(core))
}
