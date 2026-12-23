// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/ActiveIframeEmbed.ts

use base::Str;
use rx::Obs;

/// Which embedded player may play; one at a time.
#[derive(Default)]
pub struct ActiveIframeEmbedStore {
    active_id: Obs<Option<Str>>,
}

impl ActiveIframeEmbedStore {
    pub fn active_id(&self) -> Option<Str> {
        self.active_id.get()
    }
    pub fn is_active(&self, id: &str) -> bool {
        self.active_id.with(|active| active.as_deref() == Some(id))
    }
    pub fn claim(&self, id: &str) {
        self.active_id.set(Some(id.to_string().into()));
    }
    pub fn release(&self, id: &str) {
        if rx::untracked(|| self.is_active(id)) {
            self.active_id.set(None);
        }
    }
}

rx::store!(pub fn active_iframe_embed() -> ActiveIframeEmbedStore = ActiveIframeEmbedStore::default(););
