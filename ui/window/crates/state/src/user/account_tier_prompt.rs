// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/auth/utils/AccountTierPrompt.ts

//! Buying is left out.

use crate::slots::{self, AccountGateFlow};
use crate::users;
use base::constants::account_tier_constants::tier_denial_errors as error_codes;
use base::constants::account_tier_constants::{account_verification_needs, tier_gated_actions as actions};
use base::Str;
use host::http::Error;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct AccountGate {
    /// `TierGatedActions`
    pub action: Str,
    /// `AccountVerificationNeeds`
    pub need: Str,
}

fn legacy_tier_code_action(code: &str) -> Option<&'static str> {
    Some(match code {
        error_codes::EMAIL_VERIFICATION_REQUIRED => actions::MESSAGE,
        error_codes::DIRECT_MESSAGE_EMAIL_VERIFICATION_REQUIRED => actions::DIRECT_MESSAGE_OPEN,
        error_codes::FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED => actions::FRIEND_REQUEST,
        error_codes::GUILD_CREATION_EMAIL_VERIFICATION_REQUIRED => actions::GUILD_CREATE,
        error_codes::GUILD_EMAIL_VERIFICATION_REQUIRED | error_codes::GUILD_VERIFICATION_REQUIRED => actions::GUILD_VERIFICATION,
        error_codes::MFA_EMAIL_VERIFICATION_REQUIRED => actions::MFA,
        error_codes::PROFILE_EMAIL_VERIFICATION_REQUIRED => actions::PROFILE_CUSTOMIZE,
        error_codes::POLL_VOTE_EMAIL_VERIFICATION_REQUIRED => actions::POLL_VOTE,
        error_codes::REACTION_EMAIL_VERIFICATION_REQUIRED => actions::REACTION,
        error_codes::REPORT_EMAIL_VERIFICATION_REQUIRED => actions::REPORT,
        error_codes::UNCLAIMED_ACCOUNT_CANNOT_ACCEPT_FRIEND_REQUESTS => actions::FRIEND_ACCEPT,
        error_codes::UNCLAIMED_ACCOUNT_CANNOT_ADD_REACTIONS => actions::REACTION,
        error_codes::UNCLAIMED_ACCOUNT_CANNOT_CREATE_APPLICATIONS => actions::APPLICATION_CREATE,
        error_codes::UNCLAIMED_ACCOUNT_CANNOT_CREATE_GUILDS => actions::GUILD_CREATE,
        error_codes::UNCLAIMED_ACCOUNT_CANNOT_JOIN_GROUP_DMS => actions::GROUP_DM,
        error_codes::UNCLAIMED_ACCOUNT_CANNOT_JOIN_ONE_ON_ONE_VOICE_CALLS => actions::CALL,
        error_codes::UNCLAIMED_ACCOUNT_CANNOT_JOIN_VOICE_CHANNELS => actions::VOICE,
        error_codes::UNCLAIMED_ACCOUNT_CANNOT_SEND_DIRECT_MESSAGES => actions::DIRECT_MESSAGE,
        error_codes::UNCLAIMED_ACCOUNT_CANNOT_SEND_FRIEND_REQUESTS => actions::FRIEND_REQUEST,
        error_codes::UNCLAIMED_ACCOUNT_CANNOT_SEND_MESSAGES => actions::MESSAGE,
        error_codes::UNCLAIMED_ACCOUNT_CANNOT_SUBMIT_REPORTS => actions::REPORT,
        error_codes::UNCLAIMED_ACCOUNT_CANNOT_VOTE => actions::POLL_VOTE,
        _ => return None,
    })
}

fn own_need() -> Option<Str> {
    rx::untracked(|| users().current_user()?.verification_need())
}

/// `failureContext(error)[name]`, when it is one of `known`.
fn context(error: &Error, name: &str, known: &[(&str, &'static str)]) -> Option<Str> {
    let body = error.body.as_ref()?;
    let nested = body.pointer("/details/context").filter(|context| context.is_object());
    let text = nested.unwrap_or(body).get(name)?.as_str()?;
    known.iter().find(|(_, value)| *value == text).map(|(_, value)| Str::Static(value))
}

pub fn describe_account_tier_block(error: &Error) -> Option<AccountGate> {
    let code = error.code.as_deref()?;
    if code == error_codes::ACCOUNT_VERIFICATION_REQUIRED {
        let action = context(error, "action", actions::ENTRIES)?;
        let need = context(error, "need", account_verification_needs::ENTRIES).or_else(own_need)?;
        return Some(AccountGate { action, need });
    }
    let action = legacy_tier_code_action(code)?;
    Some(AccountGate { action: Str::Static(action), need: own_need()? })
}

pub fn prompt_for_account_gate(gate: AccountGate, retry: Option<Rc<dyn Fn()>>) -> bool {
    if !rx::untracked(|| users().current_user()).is_some_and(|me| me.reports_account_tier()) {
        return false;
    }
    slots::ACCOUNT_GATE_FLOW.call(AccountGateFlow { action: gate.action, need: gate.need, retry });
    true
}

/// Whether that was it; then the person is asked for what is missing.
pub fn prompt_for_account_tier(error: &Error, retry: Option<Rc<dyn Fn()>>) -> bool {
    describe_account_tier_block(error).is_some_and(|gate| prompt_for_account_gate(gate, retry))
}
