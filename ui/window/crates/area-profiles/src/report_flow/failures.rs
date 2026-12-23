// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/moderation/components/report_flow/ReportFlowModal.tsx and
// fluxer_app/src/features/moderation/utils/ReportVerificationGate.tsx

//! Why a report was not taken, in words.

use super::target::Context;
use base::constants::account_tier_constants::{account_verification_needs as needs, tier_gated_actions};
use base::constants::api_error_codes::api_error_codes as codes;
use base::constants::account_config_constants::email_delivery_states;
use base::{tr, Str};
use host::http::Error;
use state::runtime_config;
use state::slots::{self, AccountGateFlow};
use state::user::account_tier_prompt::{describe_account_tier_block, prompt_for_account_tier};

const ACCOUNT_SETUP_CODES: [&str; 3] = [
    codes::ACCOUNT_VERIFICATION_REQUIRED,
    codes::REPORT_EMAIL_VERIFICATION_REQUIRED,
    codes::UNCLAIMED_ACCOUNT_CANNOT_SUBMIT_REPORTS,
];

pub fn needs_account_setup(error: &Error) -> bool {
    error.code.as_deref().is_some_and(|code| ACCOUNT_SETUP_CODES.contains(&code))
}

pub fn open_account_setup(error: &Error) {
    if prompt_for_account_tier(error, None) {
        return;
    }
    if error.has_code(codes::UNCLAIMED_ACCOUNT_CANNOT_SUBMIT_REPORTS) {
        let (action, need) = (Str::Static(tier_gated_actions::REPORT), Str::Static(needs::ADD_EMAIL));
        slots::ACCOUNT_GATE_FLOW.call(AccountGateFlow { action, need, retry: None });
        return;
    }
    slots::OPEN_USER_SETTINGS.call(Some("account_security"));
}

/// The server knows this form no longer, so the questions start again.
pub fn is_outdated(error: &Error) -> bool {
    error.has_code(codes::REPORT_FLOW_OUTDATED) || error.has_code(codes::INVALID_REPORT_FLOW_ANSWERS)
}

fn is_rejected(error: &Error) -> bool {
    let code = error.code.as_deref().unwrap_or_default();
    code == codes::REPORT_BANNED || code.starts_with("UNKNOWN_") || code.starts_with("CANNOT_REPORT_")
}

/// Trying again would not help.
pub fn is_terminal(error: &Error) -> bool {
    error.has_code(codes::CONFLICT) || is_rejected(error)
}

fn submit_failed() -> Str {
    tr!("Your report didn't go through. Try again.")
}

pub fn describe(context: &Context, error: &Error) -> Str {
    if error.has_code(codes::CONFLICT) {
        return match context.kind() {
            "message" => tr!("You've already reported this message."),
            "user" => tr!("You've already reported this profile today."),
            _ => tr!("You've already reported this community."),
        };
    }
    if error.has_code(codes::RATE_LIMITED) || error.status == 429 {
        return tr!("You're sending reports too quickly. Try again later.");
    }
    error.message.clone().filter(|_| is_rejected(error)).unwrap_or_else(submit_failed)
}

/// `accountGateReason`, as far as a report asks for it.
pub fn describe_account_setup(error: &Error) -> Str {
    let Some(gate) = describe_account_tier_block(error) else {
        return error.message.clone().unwrap_or_else(submit_failed);
    };
    match &*gate.need {
        needs::CONFIRM_EMAIL => tr!("Confirm your email to submit reports."),
        needs::SET_PASSWORD => tr!("Set a password to submit reports."),
        _ if runtime_config().email_delivery_state() == email_delivery_states::ON => tr!("Add an email to submit reports."),
        _ => tr!("Add an email and a password to submit reports."),
    }
}
