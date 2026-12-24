// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/PresentedIncomingCall.ts

use base::Id;
use rx::Obs;

/// The channel of the call that rings on the screen.
#[derive(Default)]
pub struct PresentedIncomingCall(Obs<Option<Id>>);

impl PresentedIncomingCall {
    pub fn channel(&self) -> Option<Id> {
        self.0.get()
    }
    pub fn present(&self, channel: Id) {
        self.0.set(Some(channel));
    }
    pub fn withdraw(&self, channel: Id) {
        if self.0.get_untracked() == Some(channel) {
            self.0.set(None);
        }
    }
}

rx::store!(pub fn presented_incoming_call() -> PresentedIncomingCall = PresentedIncomingCall::default(););
