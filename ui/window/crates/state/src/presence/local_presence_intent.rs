// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/presence/state/LocalPresenceIntent.ts

use super::local_presence::local_presence;
use crate::user::custom_status::CustomStatus;
use base::Str;

/// How the user wants to be seen, for the moments in which the settings are not there yet.
#[derive(Clone, Debug, PartialEq)]
pub struct AccountPresenceIntent {
    pub status: Str,
    pub status_resets_at: Option<f64>,
    pub status_resets_to: Option<Str>,
    pub custom_status: Option<CustomStatus>,
    pub captured_at: f64,
}

pub fn capture_local_presence_intent() -> Option<AccountPresenceIntent> {
    local_presence().capture_intent()
}

pub fn restore_local_presence_intent(intent: Option<&AccountPresenceIntent>) {
    local_presence().restore_intent(intent);
}
