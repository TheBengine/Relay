// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/VoiceCallFullscreen.ts

use base::Str;
use rx::{batch, Obs, ObsMap};

#[derive(Default)]
pub struct VoiceCallFullscreen {
    active_scope_key: Obs<Option<Str>>,
    fullscreen_request_nonce: Obs<u32>,
    mounted_scopes: ObsMap<Str, u32>,
}

impl VoiceCallFullscreen {
    pub fn active_scope_key(&self) -> Option<Str> {
        self.active_scope_key.get()
    }
    pub fn fullscreen_request_nonce(&self) -> u32 {
        self.fullscreen_request_nonce.get()
    }
    pub fn is_active(&self) -> bool {
        self.active_scope_key.with(Option::is_some)
    }
    pub fn is_scope_active(&self, scope: &str) -> bool {
        self.active_scope_key.with(|active| active.as_deref() == Some(scope))
    }
    pub fn open(&self, scope: &Str) {
        batch(|| {
            self.active_scope_key.set(Some(scope.clone()));
            self.fullscreen_request_nonce.update(|nonce| *nonce += 1);
        });
    }
    /// `None`: whichever it is.
    pub fn close(&self, scope: Option<&str>) {
        if scope.is_none_or(|scope| rx::untracked(|| self.is_scope_active(scope))) {
            self.active_scope_key.set(None);
        }
    }
    pub fn mount_scope(&self, scope: &Str) {
        let count = rx::untracked(|| self.mounted_scopes.get(scope)).unwrap_or(0);
        self.mounted_scopes.insert(scope.clone(), count + 1);
    }
    pub fn unmount_scope(&self, scope: &Str) {
        match rx::untracked(|| self.mounted_scopes.get(scope)) {
            Some(count) if count > 1 => self.mounted_scopes.insert(scope.clone(), count - 1),
            _ => {
                self.mounted_scopes.remove(scope);
            }
        }
    }
    pub fn has_mounted_scope(&self, scope: &Str) -> bool {
        self.mounted_scopes.contains(scope)
    }
}

rx::store!(pub fn voice_call_fullscreen() -> VoiceCallFullscreen = VoiceCallFullscreen::default(););
