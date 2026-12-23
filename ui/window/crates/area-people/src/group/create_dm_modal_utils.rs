// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/utils/CreateDMModalUtils.tsx

use base::constants::account_tier_constants::tier_gated_actions;
use state::user::account_gates::{can_perform, AccountGateResult};
use state::User;

/// What keeps this account from opening conversations; `None` when nothing does.
pub fn get_create_dm_restriction(user: Option<&User>) -> Option<AccountGateResult> {
    Some(can_perform(user, tier_gated_actions::DIRECT_MESSAGE_OPEN, false)).filter(|gate| !gate.allowed)
}
