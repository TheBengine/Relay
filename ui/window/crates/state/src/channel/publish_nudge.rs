// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/PublishNudge.ts

#[allow(unused_imports)]
use crate::channel::awaited::*;
use crate::{messaging_messages, Message};
use base::constants::channel_constants::{message_states, message_types};
use base::Id;
use host::synced::{field, preferences::AnnouncementPromptsState, synced_field};
use rx::{Obs, ObsSet};

fn is_publish_candidate(message: &Message) -> bool {
    message.is_current_user_author()
        && message.state == message_states::SENT
        && message.kind == message_types::DEFAULT
        && !message.is_crosspost_copy()
}

#[derive(Default)]
pub struct PublishNudgeStore {
    hide_publish_nudge: Obs<bool>,
    dismissed_message_ids: ObsSet<Id>,
}

impl PublishNudgeStore {
    pub fn hide_publish_nudge(&self) -> bool {
        self.hide_publish_nudge.get()
    }
    pub fn dismiss(&self, message_id: Id) {
        self.dismissed_message_ids.insert(message_id);
    }
    pub fn hide_forever(&self) {
        self.hide_publish_nudge.set(true);
    }
    pub fn should_show(&self, message: &Message, can_crosspost: bool) -> bool {
        if self.hide_publish_nudge() || !can_crosspost || message.is_crossposted() {
            return false;
        }
        if !is_publish_candidate(message) || self.dismissed_message_ids.contains(&message.id) {
            return false;
        }
        messaging_messages().version();
        if !messaging_messages().has_newest_messages(message.channel_id) {
            return false;
        }
        let cached = messaging_messages().get_cached_messages(message.channel_id);
        let newest_own = cached.and_then(|messages| messages.search_from_newest(is_publish_candidate));
        newest_own.is_some_and(|newest| newest.id == message.id)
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
