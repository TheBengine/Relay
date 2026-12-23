// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/media_player/hooks/useMediaPlayer.ts, useMetadataPreload.ts and voice/hooks/useInAppMediaSoundCapture.ts.
// Without what gives a recording a new address: those of Relay do not run out.

use super::seek_utils::{
    clamp_media_time, clear_pending_seek_target, detach_media_element_source, go_to, read_pending_seek_target,
};
use serde_json::{Map, Value};
use view::prelude::*;
use view::web::HtmlMediaElement;
use wasm_bindgen_futures::JsFuture;

const PLAYBACK_RATE_STORAGE_KEY: &str = "fluxer:media:playbackRates";

/// Why it stands still although it was playing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hold {
    User,
    HiddenDocument,
    Seek,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PlayerState {
    pub is_playing: bool,
    pub is_paused: bool,
    pub is_ended: bool,
    pub is_buffering: bool,
    pub playback_rate: f64,
    pub has_error: bool,
}

pub struct MediaPlayerOptions {
    /// `video` or `audio`: each keeps its own speed.
    pub kind: &'static str,
    pub auto_play: bool,
    pub looped: bool,
    pub on_play: Option<Callback>,
    pub on_ended: Option<Callback>,
    pub on_loaded_metadata: Option<Callback<HtmlMediaElement>>,
}

/// What controls one recording.
#[derive(Clone, Copy)]
pub struct MediaPlayer {
    pub media: Ref<Option<HtmlMediaElement>>,
    state: State<PlayerState>,
    hold: Ref<Option<Hold>>,
    recovers_when_ready: Ref<bool>,
    kind: &'static str,
}

fn stored_rates() -> Map<String, Value> {
    host::storage::app().get_json(PLAYBACK_RATE_STORAGE_KEY).unwrap_or_default()
}
fn stored_rate(kind: &str) -> f64 {
    let rate = stored_rates().get(kind).and_then(Value::as_f64);
    rate.filter(|rate| (0.25..=4.0).contains(rate)).unwrap_or(1.0)
}

impl MediaPlayer {
    pub fn state(self) -> PlayerState {
        self.state.get()
    }

    pub fn play(self) {
        let Some(media) = self.media.get() else { return };
        let Ok(started) = media.play() else { return };
        view::spawn(async move {
            match JsFuture::from(started).await {
                Ok(_) => self.state.update(|state| state.has_error = false),
                Err(error) => {
                    let error = error.dyn_into::<web::DomException>();
                    let name = error.as_ref().map(web::DomException::name).unwrap_or_default();
                    let message = error.as_ref().map(web::DomException::message).unwrap_or_default();
                    let is_interrupted = name == "AbortError" || message.to_lowercase().contains("interrupted");
                    if !is_interrupted && name != "NotAllowedError" {
                        self.state.update(|state| state.has_error = true);
                    }
                }
            }
        });
    }
    pub fn pause(self, why: Hold) {
        if let Some(media) = self.media.get() {
            self.hold.set(Some(why));
            let _ = media.pause();
        }
    }
    /// Plays on if it stands still for this reason.
    pub fn resume_hold(self, why: Hold) -> bool {
        let releases = self.release_hold(why);
        if releases {
            self.play();
        }
        releases
    }
    pub fn release_hold(self, why: Hold) -> bool {
        let holds = self.hold.get() == Some(why);
        if holds {
            self.hold.set(None);
        }
        holds
    }
    pub fn toggle(self) {
        match self.media.get() {
            Some(media) if media.paused() => self.play(),
            Some(_) => self.pause(Hold::User),
            None => {}
        }
    }
    pub fn seek_relative(self, delta: f64) {
        if let Some(media) = self.media.get() {
            let from = read_pending_seek_target(Some(&media)).unwrap_or_else(|| media.current_time());
            go_to(&media, clamp_media_time(from + delta, media.duration()));
        }
    }
    pub fn set_playback_rate(self, rate: f64) {
        let Some(media) = self.media.get() else { return };
        let rate = rate.clamp(0.25, 4.0);
        media.set_default_playback_rate(rate);
        media.set_playback_rate(rate);
        let mut rates = stored_rates();
        rates.insert(self.kind.to_owned(), rate.into());
        host::storage::app().set_json(PLAYBACK_RATE_STORAGE_KEY, &rates);
    }

    fn change(self, change: impl FnOnce(&mut PlayerState)) {
        let mut state = rx::untracked(|| self.state.get());
        change(&mut state);
        self.state.set(state);
    }
    fn failed(self) {
        self.recovers_when_ready.set(false);
        self.change(|state| state.is_buffering = false);
    }
    fn ready(self, media: &HtmlMediaElement) {
        self.change(|state| state.is_buffering = false);
        if self.recovers_when_ready.replace(false) && self.hold.get().is_none() && media.paused() {
            self.play();
        }
    }
    fn stopped(self, is_ended: bool) {
        self.change(|state| {
            state.is_playing = false;
            state.is_paused = true;
            if is_ended {
                state.is_ended = true;
                state.is_buffering = false;
            }
        });
    }
}

pub fn use_media_player(options: MediaPlayerOptions) -> MediaPlayer {
    let MediaPlayerOptions { kind, auto_play, looped, on_play, on_ended, on_loaded_metadata } = options;
    let media = use_ref(|| None::<HtmlMediaElement>);
    let player = MediaPlayer {
        media,
        state: use_state(|| PlayerState {
            is_playing: false,
            is_paused: true,
            is_ended: false,
            is_buffering: false,
            playback_rate: stored_rate(kind),
            has_error: false,
        }),
        hold: use_ref(|| None),
        recovers_when_ready: use_ref(|| false),
        kind,
    };
    let run = |told: Option<Callback>| use_latest(move |()| if let Some(told) = &told { told.run() });
    let on_play = run(on_play);
    let on_ended = run(on_ended);
    let on_loaded = use_latest(move |media: HtmlMediaElement| {
        if let Some(told) = &on_loaded_metadata {
            told.call(media);
        }
    });

    // `useInAppMediaSoundCapture`
    use_effect((), move || {
        let media = media.get()?;
        if media.cross_origin().is_none() {
            media.set_cross_origin(Some("anonymous"));
        }
        let slot = &state::slots::ROUTE_MEDIA_FOR_SOUND_CAPTURE;
        let detach = if slot.is_filled() { slot.call(media) } else { None };
        detach.map(|detach| Cleanup::new(move || detach.run()))
    });
    use_effect((), move || {
        let Some(media) = media.get() else { return };
        let rate = rx::untracked(|| player.state()).playback_rate;
        media.set_default_playback_rate(rate);
        media.set_playback_rate(rate);
        media.set_loop(looped);
    });
    use_effect((), move || {
        let media = media.get()?;
        let mut listeners = Vec::new();
        let mut on = |kind: &'static str, told: Box<dyn Fn(&HtmlMediaElement)>| {
            let heard = media.clone();
            listeners.push(Listener::new(&media, kind, move |_: web::Event| told(&heard)));
        };
        on("play", Box::new(move |_| {
            player.hold.set(None);
            player.change(|state| {
                state.is_playing = true;
                state.is_paused = false;
                state.is_ended = false;
            });
            on_play.run();
        }));
        on("pause", Box::new(move |_| player.stopped(false)));
        on("ended", Box::new(move |media| {
            clear_pending_seek_target(media);
            player.hold.set(None);
            player.stopped(true);
            on_ended.run();
        }));
        on("loadedmetadata", Box::new(with!((on_loaded) move |media| on_loaded.call(media.clone()))));
        on("waiting", Box::new(move |media| {
            if !media.paused() {
                player.recovers_when_ready.set(true);
            }
            player.change(|state| state.is_buffering = true);
        }));
        for kind in ["canplay", "canplaythrough"] {
            on(kind, Box::new(move |media| player.ready(media)));
        }
        on("stalled", Box::new(move |_| player.change(|state| state.is_buffering = true)));
        for kind in ["abort", "emptied"] {
            on(kind, Box::new(move |_| player.failed()));
        }
        on("seeked", Box::new(clear_pending_seek_target));
        on("ratechange", Box::new(move |media| player.change(|state| state.playback_rate = media.playback_rate())));
        on("error", Box::new(move |_| {
            player.failed();
            player.change(|state| state.has_error = true);
        }));
        on("loadstart", Box::new(move |media| {
            clear_pending_seek_target(media);
            player.hold.set(None);
            player.recovers_when_ready.set(false);
            player.change(|state| {
                *state = PlayerState {
                    is_playing: false,
                    is_paused: true,
                    is_ended: false,
                    is_buffering: false,
                    has_error: false,
                    ..*state
                }
            });
        }));
        if media.ready_state() >= HtmlMediaElement::HAVE_METADATA {
            on_loaded.call(media.clone());
        }
        if !media.paused() {
            player.change(|state| {
                state.is_playing = true;
                state.is_paused = false;
                state.is_ended = false;
            });
        }
        Some(Cleanup::new(move || drop(listeners)))
    });
    use_effect(auto_play, move || {
        let media = media.get().filter(|_| auto_play)?;
        let attempt = move |media: &HtmlMediaElement| {
            if let Ok(started) = media.play() {
                view::spawn(async move { drop(JsFuture::from(started).await) });
            }
        };
        attempt(&media);
        let heard = media.clone();
        Some(Listener::new(&media, "loadstart", move |_: web::Event| attempt(&heard)))
    });
    use_layout_effect((), move || {
        let known = media.get();
        move || {
            if let Some(media) = known {
                detach_media_element_source(&media);
            }
        }
    });
    player
}

/// `useMetadataPreload`: the address and `preload` of the element, and what to do when the pointer comes.
pub fn use_metadata_preload(src: Str, has_started: bool) -> (Callback, Option<Str>, &'static str) {
    let wants_metadata = use_state(|| false);
    let wants = wants_metadata.get();
    (
        use_callback((), move |()| wants_metadata.set(true)),
        (has_started || wants).then_some(src),
        if wants { "metadata" } else { "none" },
    )
}
