// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/utils/UserLimits.ts

use super::limit_resolver_adapter::{resolve, resolve_restricted, resolve_stock, stock_limit};
use crate::User;

/// My own limit; 0 counts as not known.
fn mine(of: impl Fn(&User) -> f64, key: &'static str) -> f64 {
    let me = crate::users().current_user_id().and_then(|id| crate::users().get_user(id));
    match me.map(|me| of(&me)) {
        Some(limit) if limit != 0.0 => limit,
        _ => resolve(key, stock_limit(key)),
    }
}

pub fn get_max_message_length() -> f64 {
    mine(User::max_message_length, "max_message_length")
}

pub fn get_max_attachments_per_message() -> f64 {
    mine(User::max_attachments_per_message, "max_attachments_per_message")
}

pub fn get_max_group_dm_recipients() -> f64 {
    mine(User::max_group_dm_recipients, "max_group_dm_recipients")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PollLimits {
    pub question_length: f64,
    pub answers: f64,
    pub answer_length: f64,
    pub duration_hours: f64,
}

pub fn get_poll_limits() -> PollLimits {
    let limit = |key| resolve(key, stock_limit(key));
    PollLimits {
        question_length: limit("max_poll_question_length"),
        answers: limit("max_poll_answers"),
        answer_length: limit("max_poll_answer_length"),
        duration_hours: limit("max_poll_duration_hours"),
    }
}

pub fn get_stock_value(key: &'static str, fallback: f64) -> f64 {
    resolve_stock(key, fallback)
}

pub fn get_restricted_value(key: &'static str, fallback: f64) -> f64 {
    resolve_restricted(key, fallback)
}

pub fn has_stock_feature(key: &'static str, fallback: bool) -> bool {
    get_stock_value(key, f64::from(u8::from(fallback))) > 0.0
}

pub fn has_restricted_feature(key: &'static str, fallback: bool) -> bool {
    get_restricted_value(key, f64::from(u8::from(fallback))) > 0.0
}
