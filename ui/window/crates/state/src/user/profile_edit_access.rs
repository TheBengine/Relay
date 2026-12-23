// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/utils/ProfileEditAccess.ts

use super::account_gates::can_perform;
use crate::user::profile::Profile;
use crate::{users, User};
use base::Id;
use base::constants::account_tier_constants::{account_tiers, tier_gated_actions};

pub fn can_open_profile_editor(user: Option<&User>) -> bool {
    let gate = can_perform(user, tier_gated_actions::PROFILE_CUSTOMIZE, false);
    gate.allowed || gate.tier == account_tiers::UNVERIFIED
}

pub fn can_edit_own_profile_badges(user_id: Id, profile: Option<&Profile>) -> bool {
    let Some((profile, me)) = profile.zip(users().current_user()) else { return false };
    me.id == user_id && can_open_profile_editor(Some(&me)) && (!profile.profile_badges.is_empty() || profile.hidden_profile_badge_count > 0)
}
