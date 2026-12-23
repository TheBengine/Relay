// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stands in for stores and commands of `state` until they are there; each is swapped here, in one place.

use state::User;

// ---- moderation/state/LocalUserSpamOverride.ts ----

/// `LocalUserSpamOverride.isUserMarkedAsSpammer`, without this person's own marks.
pub fn is_user_marked_as_spammer(user: &User) -> bool {
    const SPAMMER: u64 = base::constants::user_constants::public_user_flags::SPAMMER as u64;
    user.flags as u64 & SPAMMER == SPAMMER
}
/// `LocalUserSpamOverride.version`
pub fn spam_override_version() -> u32 {
    0
}
