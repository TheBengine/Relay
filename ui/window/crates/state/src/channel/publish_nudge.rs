// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/PublishNudge.ts

#[allow(unused_imports)]
use crate::{messaging_messages, Message};
use base::Id;
use host::synced::{field, preferences::AnnouncementPromptsState, synced_field};
use rx::{Obs, ObsSet};

#[derive(Default)]
pub struct PublishNudgeStore {
    hide_publish_nudge: Obs<bool>,
    dismissed_message_ids: ObsSet<Id>,
}

impl PublishNudgeStore {
    pub fn hide_publish_nudge(&self) -> bool {
        self.hide_publish_nudge.get()
    }
    pub fn reset(&self) {
        self.dismissed_message_ids.clear();
    }
}

rx::store!(pub fn publish_nudge() -> PublishNudgeStore = PublishNudgeStore::default(););

pub fn start() {
    synced_field(
        field::ANNOUNCEMENT_PROMPTS,
        publish_nudge(),
        |store| AnnouncementPromptsState { hide_publish_nudge: store.hide_publish_nudge(), ..Default::default() },
        |store, message| store.hide_publish_nudge.set(message.hide_publish_nudge),
    )
    .start();
}
