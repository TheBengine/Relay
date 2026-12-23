// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/constants/src/AccountTierRules.ts and AccountTierConstants.ts

//! What an account may do before it is confirmed. Tiers, modes, actions, needs and codes are words of the wire.

use crate::constants::account_config_constants::{
    email_code_availability as code, email_delivery_states as delivery, interaction_tier_modes::ENFORCED,
    verification_bases as basis,
};
use crate::constants::account_identity_constants::account_identity_modes::USERNAME;
use crate::constants::account_tier_constants::{
    account_tiers as tiers, account_verification_needs as needs, local_credential_kinds as credential,
    purchase_blocked_reasons as blocked, tier_denial_errors as e, tier_gated_actions as action,
};
use crate::constants::user_trait_constants::user_traits::SSO;

type Word = &'static str;

/// `localCredentialKindOf`
pub fn local_credential(has_password: bool, has_passkey: bool) -> Word {
    match (has_password, has_passkey) {
        (true, true) => credential::PASSWORD_AND_PASSKEY,
        (true, false) => credential::PASSWORD,
        (false, true) => credential::PASSKEY,
        (false, false) => credential::NONE,
    }
}

/// `resolveEffectiveVerificationBasis`
pub fn effective_basis(identity_mode: &str, chosen: &str, delivery_state: &str) -> Word {
    let local = identity_mode == USERNAME || delivery_state != delivery::ON || chosen == basis::LOCAL_CREDENTIAL;
    if local {
        basis::LOCAL_CREDENTIAL
    } else {
        basis::CONFIRMED_EMAIL
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Facts<'a> {
    /// Bots and the system itself.
    pub is_program: bool,
    pub signs_in_elsewhere: bool,
    pub identity_mode: &'a str,
    pub effective_basis: &'a str,
    pub has_email: bool,
    pub email_verified: bool,
    pub local_credential: &'a str,
}
impl Facts<'_> {
    /// For `signs_in_elsewhere`.
    pub fn has_sso<'a>(traits: impl IntoIterator<Item = &'a str>) -> bool {
        traits.into_iter().any(|name| name == SSO)
    }
}

/// `resolveAccountTier`
pub fn tier(of: &Facts) -> Word {
    let by_credential = if of.local_credential == credential::NONE { tiers::UNCLAIMED } else { tiers::VERIFIED };
    if of.is_program || of.signs_in_elsewhere {
        tiers::VERIFIED
    } else if of.identity_mode == USERNAME {
        by_credential
    } else if !of.has_email {
        tiers::UNCLAIMED
    } else if of.effective_basis == basis::LOCAL_CREDENTIAL {
        by_credential
    } else if of.email_verified {
        tiers::VERIFIED
    } else {
        tiers::UNVERIFIED
    }
}

/// `resolveVerificationNeed`
pub fn need(tier: &str, identity_mode: &str, has_email: bool) -> Option<Word> {
    match tier {
        tiers::UNVERIFIED => Some(needs::CONFIRM_EMAIL),
        tiers::UNCLAIMED if identity_mode == USERNAME || has_email => Some(needs::SET_PASSWORD),
        tiers::UNCLAIMED => Some(needs::ADD_EMAIL),
        _ => None,
    }
}

/// The refusals of an unclaimed and of an unverified account.
type Refusals = (Option<Word>, Option<Word>);

fn refusals(enforced: bool, asked: &str) -> Refusals {
    // The same in both modes, or only when tiers are enforced.
    let both = |unclaimed, unverified| (Some(unclaimed), Some(unverified));
    let firmer = |unclaimed, unverified| (Some(unclaimed), enforced.then_some(unverified));
    let only_enforced = || match enforced {
        true => both(e::ACCOUNT_VERIFICATION_REQUIRED, e::ACCOUNT_VERIFICATION_REQUIRED),
        false => (None, None),
    };
    let call = e::UNCLAIMED_ACCOUNT_CANNOT_JOIN_ONE_ON_ONE_VOICE_CALLS;
    let message = both(e::UNCLAIMED_ACCOUNT_CANNOT_SEND_MESSAGES, e::EMAIL_VERIFICATION_REQUIRED);
    match asked {
        action::REACTION => both(e::UNCLAIMED_ACCOUNT_CANNOT_ADD_REACTIONS, e::REACTION_EMAIL_VERIFICATION_REQUIRED),
        action::POLL_VOTE => both(e::UNCLAIMED_ACCOUNT_CANNOT_VOTE, e::POLL_VOTE_EMAIL_VERIFICATION_REQUIRED),
        action::FRIEND_REQUEST => {
            both(e::UNCLAIMED_ACCOUNT_CANNOT_SEND_FRIEND_REQUESTS, e::FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED)
        }
        action::GUILD_CREATE => {
            both(e::UNCLAIMED_ACCOUNT_CANNOT_CREATE_GUILDS, e::GUILD_CREATION_EMAIL_VERIFICATION_REQUIRED)
        }
        action::GIFT_REDEEM => (Some(e::ACCOUNT_VERIFICATION_REQUIRED), None),
        action::REPORT => both(e::UNCLAIMED_ACCOUNT_CANNOT_SUBMIT_REPORTS, e::REPORT_EMAIL_VERIFICATION_REQUIRED),
        action::MFA => both(e::MFA_EMAIL_VERIFICATION_REQUIRED, e::MFA_EMAIL_VERIFICATION_REQUIRED),
        action::GUILD_VERIFICATION => both(e::GUILD_VERIFICATION_REQUIRED, e::GUILD_EMAIL_VERIFICATION_REQUIRED),

        action::MESSAGE => (message.0, message.1.filter(|_| enforced)),
        action::TYPING if enforced => message,
        action::DIRECT_MESSAGE => {
            firmer(e::UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES, e::DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED)
        }
        action::DIRECT_MESSAGE_OPEN => {
            both(e::UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES, e::DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED)
        }
        action::GROUP_DM => {
            firmer(e::UNCLAIMED_ACCOUNT_CANNOT_JOIN_GROUP_DMS, e::DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED)
        }
        action::FRIEND_ACCEPT => {
            firmer(e::UNCLAIMED_ACCOUNT_CANNOT_ACCEPT_FRIEND_REQUESTS, e::FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED)
        }
        action::VOICE => firmer(e::UNCLAIMED_ACCOUNT_CANNOT_JOIN_VOICE_CHANNELS, e::ACCOUNT_VERIFICATION_REQUIRED),
        action::CALL => firmer(call, e::ACCOUNT_VERIFICATION_REQUIRED),
        action::GROUP_CALL if enforced => both(call, e::ACCOUNT_VERIFICATION_REQUIRED),
        action::APPLICATION_CREATE => {
            firmer(e::UNCLAIMED_ACCOUNT_CANNOT_CREATE_APPLICATIONS, e::ACCOUNT_VERIFICATION_REQUIRED)
        }
        action::INVITE_CREATE
        | action::GUILD_JOIN
        | action::THREAD_JOIN
        | action::CHANNEL_FOLLOW
        | action::OWNERSHIP_TRANSFER => only_enforced(),
        action::PROFILE_CUSTOMIZE if !enforced => {
            both(e::UNCLAIMED_ACCOUNTS_CAN_ONLY_SET_EMAIL_VIA_TOKEN, e::PROFILE_EMAIL_VERIFICATION_REQUIRED)
        }
        _ => (None, None),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Gate<'a> {
    pub tier: &'a str,
    pub mode: &'a str,
    pub action: &'a str,
    pub identity_mode: &'a str,
    pub has_email: bool,
    pub guild_join_gate_applies: bool,
    /// The only exemption there is.
    pub is_guild_owner: bool,
}

/// `TierGateDenial`, without the action and the tier that were asked with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Denial {
    pub need: Word,
    pub code: Word,
}

/// `evaluateTierGate`
pub fn gate(on: &Gate) -> Result<(), Denial> {
    let enforced = on.mode == ENFORCED;
    let exempt = enforced && on.action == action::GUILD_JOIN && !on.guild_join_gate_applies
        || !enforced && on.action == action::VOICE && on.is_guild_owner;
    let (unclaimed, unverified) = refusals(enforced, on.action);
    let refusal = match on.tier {
        tiers::UNCLAIMED => unclaimed,
        tiers::UNVERIFIED => unverified,
        _ => None,
    };
    match (refusal.filter(|_| !exempt), need(on.tier, on.identity_mode, on.has_email)) {
        (Some(_), Some(need @ needs::SET_PASSWORD)) => Err(Denial { need, code: e::ACCOUNT_VERIFICATION_REQUIRED }),
        (Some(code), Some(need)) => Err(Denial { need, code }),
        _ => Ok(()),
    }
}

/// `resolveEmailCodeAvailability`
pub fn email_codes(identity_mode: &str, delivery_state: &str, has_email: bool, email_verified: bool) -> Word {
    if identity_mode == USERNAME {
        code::IDENTITY_MODE_USERNAME
    } else if delivery_state != delivery::ON {
        code::DELIVERY_OFF
    } else if !has_email || !email_verified {
        code::NO_OWNED_EMAIL
    } else {
        code::AVAILABLE
    }
}

/// `resolvePurchaseBlockedReason`
pub fn purchase_blocked(tier: &str) -> Option<Word> {
    match tier {
        tiers::UNCLAIMED => Some(blocked::UNCLAIMED),
        tiers::UNVERIFIED => Some(blocked::EMAIL_UNVERIFIED),
        _ => None,
    }
}
