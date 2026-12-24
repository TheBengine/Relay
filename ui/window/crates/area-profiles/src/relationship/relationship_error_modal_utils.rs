// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/relationship/components/alerts/RelationshipErrorModalUtils.tsx

use base::constants::api_error_codes::api_error_codes as codes;
use base::{tr, Str};
use host::http::Error;
use state::user::account_tier_prompt::prompt_for_account_tier;
use ui::dialogs::alerts::show_generic_error_modal;

fn said(error: &Error, otherwise: Str) -> Str {
    error.message.clone().filter(|message| !message.is_empty()).unwrap_or(otherwise)
}

fn friends_disabled() -> Str {
    tr!("Friend requests are turned off on this instance.")
}

pub fn show_send_friend_request_error_modal(error: &Error) {
    if prompt_for_account_tier(error, None) {
        return;
    }
    let message = match error.code.as_deref() {
        Some(codes::FRIEND_REQUEST_BLOCKED) => tr!("They're not accepting friend requests right now."),
        Some(codes::CANNOT_SEND_FRIEND_REQUEST_TO_BLOCKED_USER) => tr!("Unblock them first to send a friend request."),
        Some(codes::CANNOT_SEND_FRIEND_REQUEST_TO_SELF) => tr!("You can't send a friend request to yourself."),
        Some(codes::ALREADY_FRIENDS) => tr!("You're already friends with this user."),
        Some(codes::UNCLAIMED_ACCOUNT_CANNOT_SEND_FRIEND_REQUESTS) => tr!("Finish signing up to send friend requests."),
        Some(codes::FRIEND_REQUEST_EMAIL_VERIFICATION_REQUIRED) => tr!("Confirm your email before sending friend requests."),
        Some(codes::MAX_FRIENDS) => tr!("Your friends list is full, or theirs is. Remove someone and try again."),
        Some(codes::FRIENDS_DISABLED) => friends_disabled(),
        _ => said(error, tr!("Couldn't send the friend request. Try again.")),
    };
    show_generic_error_modal(Some(tr!("Couldn't send friend request")), message);
}

pub fn show_accept_friend_request_error_modal(error: &Error) {
    if prompt_for_account_tier(error, None) {
        return;
    }
    let message = match error.code.as_deref() {
        Some(codes::UNKNOWN_USER | codes::FRIEND_REQUEST_BLOCKED) => {
            tr!("That friend request is no longer available. Refresh and try again.")
        }
        Some(codes::UNCLAIMED_ACCOUNT_CANNOT_ACCEPT_FRIEND_REQUESTS) => tr!("Finish signing up to accept friend requests."),
        Some(codes::MAX_FRIENDS) => tr!("Your friends list is full, or theirs is. Remove someone and try again."),
        Some(codes::FRIENDS_DISABLED) => friends_disabled(),
        _ => said(error, tr!("Couldn't accept the friend request. Try again.")),
    };
    show_generic_error_modal(Some(tr!("Couldn't accept friend request")), message);
}

pub fn show_cancel_friend_request_error_modal(error: &Error) {
    let message = said(error, tr!("Couldn't cancel the friend request. Try again."));
    show_generic_error_modal(Some(tr!("Couldn't cancel friend request")), message);
}

pub fn show_remove_friend_error_modal(error: &Error) {
    let message = said(error, tr!("Couldn't remove this friend. Try again."));
    show_generic_error_modal(Some(tr!("Couldn't remove friend")), message);
}

pub fn show_block_user_error_modal(error: &Error) {
    let message = if error.has_code(codes::CANNOT_BLOCK_SYSTEM_USER) {
        tr!("This account can't be blocked.")
    } else {
        said(error, tr!("Couldn't block this user. Try again."))
    };
    show_generic_error_modal(Some(tr!("Couldn't block user")), message);
}

pub fn show_unblock_user_error_modal(error: &Error) {
    let message = said(error, tr!("Couldn't unblock this user. Try again."));
    show_generic_error_modal(Some(tr!("Couldn't unblock user")), message);
}

pub fn show_ignore_friend_request_error_modal(error: &Error) {
    let message = said(error, tr!("Couldn't ignore the friend request. Try again."));
    show_generic_error_modal(Some(tr!("Couldn't ignore friend request")), message);
}
