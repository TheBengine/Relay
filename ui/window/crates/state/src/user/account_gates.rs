// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/utils/AccountGates.ts

mod account_tier_rules;

use crate::{runtime_config, User};
pub use account_tier_rules::{evaluate_tier_gate, resolve_verification_need, TierGateInput};
use base::constants::account_config_constants::guild_join_gates;
use base::constants::account_tier_constants::{account_tiers, account_verification_needs};
use base::Str;

#[derive(Clone, Debug, PartialEq)]
pub struct AccountGateResult {
    pub allowed: bool,
    /// `TierGatedActions`
    pub action: &'static str,
    /// `AccountTiers`
    pub tier: Str,
    /// `AccountVerificationNeeds`
    pub need: Option<Str>,
    /// `TierDenialErrors`, unless it is allowed.
    pub error_code: Option<&'static str>,
}

/// Whether this account may do that: some servers want a confirmed address or a password first.
pub fn can_perform(user: Option<&User>, action: &'static str, is_guild_owner: bool) -> AccountGateResult {
    let config = runtime_config();
    let tier = user.map_or(Str::Static(account_tiers::UNCLAIMED), User::account_tier);
    let has_email = user.is_some_and(|user| user.email.value().is_some());
    let identity_mode = config.account_identity();
    let denial = evaluate_tier_gate(&TierGateInput {
        tier: &tier,
        mode: &config.interaction_tier(),
        action,
        identity_mode: &identity_mode,
        has_email,
        guild_join_gate_applies: config.guild_join_gate() != guild_join_gates::OFF,
        is_guild_owner,
    });
    if let Some((need, error_code)) = denial {
        return AccountGateResult { allowed: false, action, tier, need: Some(Str::Static(need)), error_code: Some(error_code) };
    }
    let need = match user {
        Some(user) => user.verification_need(),
        None => resolve_verification_need(&tier, &identity_mode, has_email).map(Str::Static),
    };
    AccountGateResult { allowed: true, action, tier, need, error_code: None }
}

pub fn needs_email_confirmation(user: Option<&User>) -> bool {
    let need = user.and_then(User::verification_need);
    runtime_config().emails_enabled() && need.is_some_and(|need| need == account_verification_needs::CONFIRM_EMAIL)
}
