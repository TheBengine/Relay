// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/media_player/hooks/useMediaVolume.ts

use view::prelude::*;
use view::web::HtmlMediaElement;

const VOLUME_STORAGE_KEY: &str = "fluxer:media_player:volume";
const MUTE_STORAGE_KEY: &str = "fluxer:media_player:muted";
const DEFAULT_VOLUME: f64 = 1.0;
const VOLUME_CURVE_EXPONENT: f64 = 2.8;
const VOLUME_SETTING_EPSILON: f64 = 1e-6;

/// What the browser is told for a place on the slider.
pub fn media_gain_from_volume_setting(setting: f64) -> f64 {
    match () {
        _ if !setting.is_finite() || setting <= 0.0 => 0.0,
        _ if setting >= 1.0 => 1.0,
        _ => setting.powf(VOLUME_CURVE_EXPONENT),
    }
}
fn volume_setting_from_media_gain(gain: f64) -> f64 {
    match () {
        _ if !gain.is_finite() || gain <= 0.0 => 0.0,
        _ if gain >= 1.0 => 1.0,
        _ => gain.powf(1.0 / VOLUME_CURVE_EXPONENT),
    }
}

/// The volume all recordings share.
#[derive(Clone, Copy)]
pub struct MediaVolume {
    media: Ref<Option<HtmlMediaElement>>,
    volume: State<f64>,
    muted: State<bool>,
    previous: Ref<f64>,
}

impl MediaVolume {
    pub fn volume(self) -> f64 {
        self.volume.get()
    }
    pub fn is_muted(self) -> bool {
        self.muted.get()
    }

    fn commit(self, volume: f64, muted: bool) {
        self.volume.set(volume);
        self.muted.set(muted);
        host::storage::app().set(VOLUME_STORAGE_KEY, media_gain_from_volume_setting(volume).to_string());
        host::storage::app().set(MUTE_STORAGE_KEY, muted.to_string());
    }
    pub fn set_volume(self, volume: f64) {
        let volume = volume.clamp(0.0, 1.0);
        if volume > 0.0 {
            self.previous.set(volume);
        }
        if let Some(media) = self.media.get() {
            media.set_volume(media_gain_from_volume_setting(volume));
            media.set_muted(volume == 0.0);
        }
        self.commit(volume, volume == 0.0);
    }
    pub fn toggle_mute(self) {
        let (volume, muted) = rx::untracked(|| (self.volume.get(), !self.muted.get()));
        let volume = if !muted && volume == 0.0 { self.previous.get() } else { volume };
        if let Some(media) = self.media.get() {
            media.set_muted(muted);
            media.set_volume(media_gain_from_volume_setting(volume));
        }
        self.commit(volume, muted);
    }
}

fn stored_volume() -> f64 {
    let stored = host::storage::app().get(VOLUME_STORAGE_KEY).and_then(|stored| stored.trim().parse::<f64>().ok());
    stored.filter(|gain| (0.0..=1.0).contains(gain)).map_or(DEFAULT_VOLUME, volume_setting_from_media_gain)
}

pub fn use_media_volume(media: Ref<Option<HtmlMediaElement>>) -> MediaVolume {
    let volume = use_state(stored_volume);
    let muted = use_state(|| host::storage::app().get(MUTE_STORAGE_KEY).as_deref() == Some("true"));
    let first = volume.get();
    let previous = use_ref(|| if first > 0.0 { first } else { DEFAULT_VOLUME });
    let shared = MediaVolume { media, volume, muted, previous };
    use_effect((volume.get(), muted.get()), move || {
        let media = media.get()?;
        media.set_volume(media_gain_from_volume_setting(volume.get()));
        media.set_muted(muted.get());
        let heard = media.clone();
        Some(Listener::new(&media, "volumechange", move |_: web::Event| {
            let setting = volume_setting_from_media_gain(heard.volume());
            if setting > 0.0 {
                previous.set(setting);
            }
            let (volume, is_muted) = rx::untracked(|| (volume.get(), muted.get()));
            if (volume - setting).abs() >= VOLUME_SETTING_EPSILON || is_muted != heard.muted() {
                shared.commit(setting, heard.muted());
            }
        }))
    });
    shared
}
