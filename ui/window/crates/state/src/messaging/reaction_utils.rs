// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ReactionUtils.ts

use base::wire::ReactionEmoji;

/// The same emoji: by id for a community's own, by character for the others.
pub fn emoji_equals(a: &ReactionEmoji, b: &ReactionEmoji) -> bool {
    match (a.id.value(), b.id.value()) {
        (None, None) => a.name == b.name,
        (a, b) => a == b,
    }
}
