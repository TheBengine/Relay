// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/constants/src/AccountTierRules.ts

use base::constants::account_config_constants::interaction_tier_modes;
use base::constants::account_identity_constants::account_identity_modes;
use base::constants::account_tier_constants::tier_denial_errors as error;
use base::constants::account_tier_constants::{account_tiers, account_verification_needs, tier_gated_actions as action};

pub fn resolve_verification_need(tier: &str, identity_mode: &str, has_email: bool) -> Option<&'static str> {
    match tier {
        account_tiers::UNVERIFIED => Some(account_verification_needs::CONFIRM_EMAIL),
        account_tiers::UNCLAIMED if identity_mode == account_identity_modes::USERNAME || has_email => {
            Some(account_verification_needs::SET_PASSWORD)
        }
        account_tiers::UNCLAIMED => Some(account_verification_needs::ADD_EMAIL),
        _ => None,
    }
}

/// What an unclaimed and an unverified account is told; `None` lets it pass.
type TierRule = (Option<&'static str>, Option<&'static str>);
const ALLOWED: TierRule = (None, None);
const VERIFICATION_REQUIRED: TierRule = (Some(error::ACCOUNT_VERIFICATION_REQUIRED), Some(error::ACCOUNT_VERIFICATION_REQUIRED));

fn legacy_rule(of: &str) -> TierRule {
    match of {
        action::MESSAGE => (Some(error::UNCLAIMED_ACCOUNT_CANNOT_SEND_MESSAGES), None),
        action::DIRECT_MESSAGE => (Some(error::UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES), None),
        action::DIRECT_MESSAGE_OPEN => {
            (Some(error::UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES), Some(error::DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED))
        }
        action::GROUP_DM => (Some(error::UNCLAIMED_ACCOUNT_CANNOT_JOIN_GROUP_DMS), None),
        action::FRIEND_ACCEPT => (Some(error::UNCLAIMED_ACCOUNT_CANNOT_ACCEPT_FRIEND_REQUESTS), None),
        action::VOICE => (Some(error::UNCLAIMED_ACCOUNT_CANNOT_JOIN_VOICE_CHANNELS), None),
        action::CALL => (Some(error::UNCLAIMED_ACCOUNT_CANNOT_JOIN_ONE_ON_ONE_VOICE_CALLS), None),
        action::APPLICATION_CREATE => (Some(error::UNCLAIMED_ACCOUNT_CANNOT_CREATE_APPLICATIONS), None),
        action::PROFILE_CUSTOMIZE => {
            (Some(error::UNCLAIMED_ACCOUNTS_CAN_ONLY_SET_EMAIL_VIA_TOKEN), Some(error::PROFILE_EMAIL_VERIFICATION_REQUIRED))
        }
        _ => shared_rule(of),
    }
}

fn enforced_rule(of: &str) -> TierRule {
    match of {
        action::MESSAGE | action::TYPING => (Some(error::UNCLAIMED_ACCOUNT_CANNOT_SEND_MESSAGES), Some(error::EMAIL_VERIFICATION_REQUIRED)),
        action::DIRECT_MESSAGE | action::DIRECT_MESSAGE_OPEN => {
            (Some(error::UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES), Some(error::DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED))
        }
        action::GROUP_DM => {
            (Some(error::UNCLAIMED_ACCOUNT_CANNOT_JOIN_GROUP_DMS), Some(error::DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED))
        }
        action::FRIEND_ACCEPT => {
            (Some(error::UNCLAIMED_ACCOUNT_CANNOT_ACCEPT_FRIEND_REQUESTS), Some(error::FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED))
        }
        action::VOICE => (Some(error::UNCLAIMED_ACCOUNT_CANNOT_JOIN_VOICE_CHANNELS), Some(error::ACCOUNT_VERIFICATION_REQUIRED)),
        action::CALL | action::GROUP_CALL => {
            (Some(error::UNCLAIMED_ACCOUNT_CANNOT_JOIN_ONE_ON_ONE_VOICE_CALLS), Some(error::ACCOUNT_VERIFICATION_REQUIRED))
        }
        action::APPLICATION_CREATE => {
            (Some(error::UNCLAIMED_ACCOUNT_CANNOT_CREATE_APPLICATIONS), Some(error::ACCOUNT_VERIFICATION_REQUIRED))
        }
        action::INVITE_CREATE | action::GUILD_JOIN | action::THREAD_JOIN | action::CHANNEL_FOLLOW | action::OWNERSHIP_TRANSFER => {
            VERIFICATION_REQUIRED
        }
        _ => shared_rule(of),
    }
}

fn shared_rule(of: &str) -> TierRule {
    match of {
        action::REACTION => (Some(error::UNCLAIMED_ACCOUNT_CANNOT_ADD_REACTIONS), Some(error::REACTION_EMAIL_VERIFICATION_REQUIRED)),
        action::POLL_VOTE => (Some(error::UNCLAIMED_ACCOUNT_CANNOT_VOTE), Some(error::POLL_VOTE_EMAIL_VERIFICATION_REQUIRED)),
        action::FRIEND_REQUEST => {
            (Some(error::UNCLAIMED_ACCOUNT_CANNOT_SEND_FRIEND_REQUESTS), Some(error::FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED))
        }
        action::GUILD_CREATE => {
            (Some(error::UNCLAIMED_ACCOUNT_CANNOT_CREATE_GUILDS), Some(error::GUILD_CREATION_EMAIL_VERIFICATION_REQUIRED))
        }
        action::GIFT_REDEEM => (Some(error::ACCOUNT_VERIFICATION_REQUIRED), None),
        action::REPORT => (Some(error::UNCLAIMED_ACCOUNT_CANNOT_SUBMIT_REPORTS), Some(error::REPORT_EMAIL_VERIFICATION_REQUIRED)),
        action::MFA => (Some(error::MFA_EMAIL_VERIFICATION_REQUIRED), Some(error::MFA_EMAIL_VERIFICATION_REQUIRED)),
        action::GUILD_VERIFICATION => (Some(error::GUILD_VERIFICATION_REQUIRED), Some(error::GUILD_EMAIL_VERIFICATION_REQUIRED)),
        _ => ALLOWED,
    }
}

pub struct TierGateInput<'a> {
    pub tier: &'a str,
    /// `InteractionTierModes`
    pub mode: &'a str,
    pub action: &'a str,
    pub identity_mode: &'a str,
    pub has_email: bool,
    pub guild_join_gate_applies: bool,
    pub is_guild_owner: bool,
}

/// What is missing and the error of a refusal; `None` when it is allowed.
pub fn evaluate_tier_gate(input: &TierGateInput) -> Option<(&'static str, &'static str)> {
    if input.tier == account_tiers::VERIFIED {
        return None;
    }
    let enforced = input.mode == interaction_tier_modes::ENFORCED;
    if enforced && input.action == action::GUILD_JOIN && !input.guild_join_gate_applies {
        return None;
    }
    if !enforced && input.action == action::VOICE && input.is_guild_owner {
        return None;
    }
    let (unclaimed, unverified) = if enforced { enforced_rule(input.action) } else { legacy_rule(input.action) };
    let denial = if input.tier == account_tiers::UNCLAIMED { unclaimed } else { unverified }?;
    let need = resolve_verification_need(input.tier, input.identity_mode, input.has_email)?;
    let by_password = need == account_verification_needs::SET_PASSWORD;
    Some((need, if by_password { error::ACCOUNT_VERIFICATION_REQUIRED } else { denial }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_may_do_what() {
        let gate = |tier, mode, action, is_guild_owner| {
            evaluate_tier_gate(&TierGateInput {
                tier,
                mode,
                action,
                identity_mode: "email",
                has_email: tier == "unverified",
                guild_join_gate_applies: false,
                is_guild_owner,
            })
        };
        assert_eq!(gate("verified", "enforced", action::MESSAGE, false), None);
        assert_eq!(gate("unclaimed", "legacy", action::MESSAGE, false), Some(("add_email", error::UNCLAIMED_ACCOUNT_CANNOT_SEND_MESSAGES)));
        assert_eq!(gate("unverified", "legacy", action::MESSAGE, false), None);
        assert_eq!(gate("unverified", "enforced", action::TYPING, false), Some(("confirm_email", error::EMAIL_VERIFICATION_REQUIRED)));
        assert_eq!(gate("unclaimed", "legacy", action::VOICE, true), None);
        assert!(gate("unclaimed", "enforced", action::VOICE, true).is_some());
        assert_eq!(gate("unclaimed", "enforced", action::GUILD_JOIN, false), None);
        assert_eq!(gate("unclaimed", "enforced", action::PROFILE_CUSTOMIZE, false), None);
    }
}
