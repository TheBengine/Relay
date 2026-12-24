// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/CallMediaPrefs.ts

use base::Str;
use rx::ObsSet;

/// Whose camera is hidden, for as long as the call lasts.
#[derive(Default)]
pub struct CallMediaPrefs(ObsSet<(Str, Str)>);

impl CallMediaPrefs {
    pub fn is_video_disabled(&self, call: &Str, identity: &Str) -> bool {
        self.0.contains(&(call.clone(), identity.clone()))
    }
    pub fn set_video_disabled(&self, call: &Str, identity: &Str, disabled: bool) {
        let key = (call.clone(), identity.clone());
        if disabled {
            self.0.insert(key);
        } else {
            self.0.remove(&key);
        }
    }
    pub fn clear_for_call(&self, call: &Str) {
        let left = rx::untracked(|| self.0.values()).into_iter().filter(|(of, _)| of != call);
        self.0.replace(left.collect::<Vec<_>>());
    }
}

rx::store!(pub fn call_media_prefs() -> CallMediaPrefs = CallMediaPrefs::default(););
