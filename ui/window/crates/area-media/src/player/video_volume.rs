// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/VideoVolume.ts

use rx::Obs;
use std::cell::Cell;

/// The volume all videos share.
pub struct VideoVolume {
    volume: Obs<f64>,
    is_muted: Obs<bool>,
    previous: Cell<f64>,
}

rx::store!(pub fn video_volume() -> VideoVolume = VideoVolume {
    volume: Obs::new(1.0),
    is_muted: Obs::new(false),
    previous: Cell::new(1.0),
};);

impl VideoVolume {
    pub fn volume(&self) -> f64 {
        self.volume.get()
    }
    pub fn is_muted(&self) -> bool {
        self.is_muted.get()
    }
    pub fn set_volume(&self, volume: f64) {
        let volume = volume.clamp(0.0, 1.0);
        self.volume.set(volume);
        if volume > 0.0 {
            self.previous.set(volume);
            self.is_muted.set(false);
        }
    }
    pub fn set_muted(&self, muted: bool) {
        self.is_muted.set(muted);
        if !muted && self.volume.get_untracked() == 0.0 {
            self.volume.set(self.previous.get());
        }
    }
    pub fn toggle_mute(&self) {
        self.set_muted(!self.is_muted.get_untracked());
    }
}

pub fn start() {
    let store = video_volume();
    host::storage::persist("VideoVolume")
        .field("volume", &store.volume)
        .field("isMuted", &store.is_muted)
        .on_rehydrated(move |_| {
            let volume = store.volume.get_untracked();
            if volume > 0.0 {
                store.previous.set(volume);
            }
        })
        .start();
}
