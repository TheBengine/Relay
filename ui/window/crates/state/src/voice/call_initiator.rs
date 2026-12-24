// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/CallInitiator.ts

use base::Id;
use rx::ObsMap;

/// Whom one's own call rang, so that hanging up stops it.
#[derive(Default)]
pub struct CallInitiatorStore {
    recipients: ObsMap<Id, Vec<Id>>,
}

impl CallInitiatorStore {
    pub fn mark_initiated(&self, channel: Id, recipients: &[Id]) {
        if recipients.is_empty() {
            self.recipients.remove(&channel);
        } else {
            self.recipients.insert(channel, recipients.to_vec());
        }
    }
    pub fn get_initiated_recipients(&self, channel: Id) -> Vec<Id> {
        self.recipients.get(&channel).unwrap_or_default()
    }
    pub fn has_initiated(&self, channel: Id) -> bool {
        self.recipients.contains(&channel)
    }
    pub fn clear_channel(&self, channel: Id) {
        self.recipients.remove(&channel);
    }
}

pub fn start() {
    crate::app::resettable_states::register("CallInitiator", || call_initiator().recipients.clear());
}

rx::store!(pub fn call_initiator() -> CallInitiatorStore = CallInitiatorStore::default(););
