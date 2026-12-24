// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/utils/DMActionUtils.tsx, voice/utils/{CallUtils,PrivateCallMenuUtils}.ts and
// user/utils/AccountGatePresentation.tsx (`accountGateReason`)

use base::constants::account_config_constants::email_delivery_states;
use base::constants::account_tier_constants::account_verification_needs as needs;
use base::{tr, Id, Str};
use host::log::Logger;
use state::channel::private_channel_commands;
use state::user::account_tier_prompt::prompt_for_account_tier;
use state::user::account_gates::AccountGateResult;
use state::{channels, relationships, runtime_config, slots};
use ui::commands::modal_commands::{self, modal};
use ui::dialogs::alerts::show_dm_action_error_modal;
use ui::dialogs::ConfirmModal;
use ui::utils::work;
use view::prelude::*;

const LOGGER: Logger = Logger::new("DMActionUtils");

fn show_error(error: &host::http::Error) {
    if !prompt_for_account_tier(error, None) {
        show_dm_action_error_modal(error.code.as_deref(), error.message.clone());
    }
}

pub async fn open_dm_channel_or_show_error(user_id: Id) {
    if let Err(error) = private_channel_commands::open_dm_channel(user_id).await {
        LOGGER.error(format!("Failed to open DM channel: {error}"));
        show_error(&error);
    }
}

/// `before` runs once the person has said yes: a window that is open closes there.
pub fn ask_to_open_blocked_dm(user_id: Id, user_name: Str, before: impl Fn() + Clone + 'static) {
    let description = tr!(
        "You blocked {userName}. You won't be able to send messages unless you unblock them.",
        userName = user_name
    );
    modal_commands::push(modal(move || jsx! {
        <ConfirmModal
            title={tr!("Open DM")}
            description={&description}
            primaryText={tr!("Open DM")}
            onPrimary={with!((before) move |_: bool| {
                before();
                work(open_dm_channel_or_show_error(user_id))
            })}
        />
    }));
}

/// Voice and video begin the same way: the camera is turned on in the call.
pub fn start_call_with_user(user_id: Id) {
    view::spawn(async move {
        match private_channel_commands::ensure_dm_channel(user_id).await {
            Ok(channel_id) => slots::START_CALL.call(channel_id),
            Err(error) => {
                LOGGER.error(format!("Failed to start call: {error}"));
                show_error(&error);
            }
        }
    });
}

pub fn has_active_direct_call_with_user(user_id: Id) -> bool {
    // Hides every "Start voice call" for people who are not friends, as in the present window.
    if !relationships().can_call(user_id) {
        return true;
    }
    let conversations = channels().dm_channels();
    let has_call = conversations.iter().any(|channel| {
        channel.is_dm() && channel.recipient_ids.contains(&user_id) && slots::ACTIVE_CALL.call(channel.id)
    });
    has_call
}

/// Why this account cannot send friend requests yet.
pub fn friend_request_gate_reason(gate: &AccountGateResult) -> Str {
    match gate.need.as_deref() {
        Some(needs::CONFIRM_EMAIL) => tr!("Confirm your email to add friends."),
        Some(needs::SET_PASSWORD) => tr!("Set a password to add friends."),
        _ if runtime_config().email_delivery_state() == email_delivery_states::ON => tr!("Add an email to add friends."),
        _ => tr!("Add an email and a password to add friends."),
    }
}
