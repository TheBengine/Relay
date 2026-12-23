// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/utils/ProfileEditAccess.ts

use super::account_gates::can_perform;
use crate::User;
use base::constants::account_tier_constants::{account_tiers, tier_gated_actions};

pub fn can_open_profile_editor(user: Option<&User>) -> bool {
    let gate = can_perform(user, tier_gated_actions::PROFILE_CUSTOMIZE, false);
    gate.allowed || gate.tier == account_tiers::UNVERIFIED
}
