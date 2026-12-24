// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/utils/VoiceParticipantIdentity.ts

use base::{Id, Str};

/// Person and connection; a part that cannot be read is missing.
pub fn parse_voice_participant_identity(identity: &str) -> (Option<Id>, Option<Str>) {
    match identity.strip_prefix("user_").and_then(|rest| rest.split_once('_')) {
        Some((user, connection)) if !connection.is_empty() => (user.parse().ok(), Some(connection.to_owned().into())),
        _ => (None, None),
    }
}

pub fn build_voice_participant_identity(user: Id, connection: &str) -> Str {
    format!("user_{user}_{connection}").into()
}
