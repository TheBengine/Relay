// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_header_components/{CallButtons.tsx,CallButtonBlock.ts} and
// user/utils/AccountGatePresentation.tsx (the reasons for calls)

use crate::commands::call_commands::{join_call, leave_call};
use crate::commands::call_utils::{request_start_call, CallKind};
use crate::engine::connection::connection;
use crate::engine::own_media::set_camera_enabled;
use base::constants::account_tier_constants::{account_verification_needs, tier_gated_actions};
use base::{tr, Id};
use icons::{PhoneIcon, VideoCameraIcon};
use shared::ChannelHeaderIcon;
use std::rc::Rc;
use ::state::channel::channel_utils::is_system_dm_channel;
use ::state::input::keybind_commands::KeybindCommand;
use ::state::slots::{AccountGateFlow, ACCOUNT_GATE_FLOW};
use ::state::user::account_gates::{can_perform, AccountGateResult};
use ::state::{call_state, local_voice_state, relationships, users, Channel};
use view::prelude::*;

#[derive(Clone)]
enum Block {
    No,
    SystemDm,
    NotFriends,
    Account(AccountGateResult),
}

pub(crate) fn is_between_strangers(channel: &Channel) -> bool {
    // A call that runs can be joined and left.
    channel.is_dm() && !call_state().has_active_call(channel.id) && !channel.recipient_ids.iter().any(|user| relationships().can_call(*user))
}

fn resolve_call_button_block(channel: &Channel) -> Block {
    if is_system_dm_channel(channel) {
        return Block::SystemDm;
    }
    if is_between_strangers(channel) {
        return Block::NotFriends;
    }
    let action = if channel.is_dm() { tier_gated_actions::CALL } else { tier_gated_actions::GROUP_CALL };
    let gate = can_perform(users().get_current_user().as_deref(), action, false);
    if gate.allowed { Block::No } else { Block::Account(gate) }
}

/// Relay's servers send no mail, so the texts for those that do are left out.
fn account_gate_reason(gate: &AccountGateResult) -> Str {
    let is_group = gate.action == tier_gated_actions::GROUP_CALL;
    match gate.need.as_deref() {
        Some(account_verification_needs::CONFIRM_EMAIL) if is_group => tr!("Confirm your email to start or join group calls."),
        Some(account_verification_needs::CONFIRM_EMAIL) => tr!("Confirm your email to start or join calls."),
        Some(account_verification_needs::SET_PASSWORD) if is_group => tr!("Set a password to start or join group calls."),
        Some(account_verification_needs::SET_PASSWORD) => tr!("Set a password to start or join calls."),
        _ if is_group => tr!("Add an email and a password to start or join group calls."),
        _ => tr!("Add an email and a password to start or join calls."),
    }
}

struct Now {
    block: Block,
    is_in_call: bool,
    has_active_call: bool,
    participant_count: usize,
}
fn now(channel: &Channel) -> Now {
    let call = connection().state();
    let participant_count = call_state().get_call(channel.id).map_or(0, |_| call_state().get_participants(channel.id).len());
    Now {
        block: resolve_call_button_block(channel),
        is_in_call: call.connected && call.channel == Some(channel.id),
        has_active_call: call_state().has_active_call(channel.id),
        participant_count,
    }
}

/// What both buttons do unless this window is in the call.
fn enter_call(block: &Block, channel: Id, has_active_call: bool, kind: CallKind) {
    if has_active_call {
        join_call(channel);
    } else if !matches!(block, Block::SystemDm | Block::NotFriends) {
        request_start_call(channel, false, kind);
    }
}
/// Asks for what the account is missing; `false`: nothing is.
fn open_account_gate_flow(block: &Block) -> bool {
    let Block::Account(gate) = block else { return false };
    if let Some(need) = gate.need.clone() {
        ACCOUNT_GATE_FLOW.call(AccountGateFlow { action: gate.action.into(), need, retry: None });
    }
    true
}
fn hint() -> Option<Str> {
    Some(tr!("Shift-click to call without ringing"))
}

#[component]
pub fn VoiceCallButton(channel: Rc<Channel>) -> Node {
    let Now { block, is_in_call, has_active_call, participant_count } = now(&channel);
    let id = channel.id;
    let is_disabled = matches!(block, Block::SystemDm | Block::NotFriends);
    let (label, tooltip_hint) = match &block {
        Block::SystemDm => (tr!("System DMs cannot host voice calls"), None),
        _ if participant_count > 0 && has_active_call && is_in_call => (tr!("Leave voice call"), None),
        _ if participant_count > 0 && has_active_call => (tr!("Join voice call"), None),
        Block::NotFriends => (tr!("Private calls are between friends"), None),
        Block::Account(gate) => (account_gate_reason(gate), None),
        Block::No if is_in_call => (tr!("Leave voice call"), None),
        Block::No if has_active_call => (tr!("Join voice call"), None),
        Block::No => (tr!("Start voice call"), hint()),
    };
    let on_click = move |_: MouseEvent| {
        if open_account_gate_flow(&block) {
        } else if is_in_call {
            leave_call(id);
        } else {
            enter_call(&block, id, has_active_call, CallKind::Voice);
        }
    };
    jsx! {
        <ChannelHeaderIcon icon={PhoneIcon::ICON} label={label} tooltipHint={tooltip_hint} isSelected={is_in_call} onClick={on_click}
            disabled={is_disabled} aria-pressed={is_in_call} keybindAction={KeybindCommand::VoiceStartDmCall}
            data-flx="channel.channel-header-components.call-buttons.voice-call-button.channel-header-icon.click" />
    }
}

#[component]
pub fn VideoCallButton(channel: Rc<Channel>) -> Node {
    let Now { block, is_in_call, has_active_call, participant_count } = now(&channel);
    let id = channel.id;
    let is_disabled = matches!(block, Block::SystemDm | Block::NotFriends);
    let self_video = is_in_call && local_voice_state().get_self_video();
    let (label, tooltip_hint) = match &block {
        Block::SystemDm => (tr!("System DMs cannot host video calls"), None),
        _ if is_in_call && self_video => (tr!("Turn off camera"), None),
        _ if is_in_call => (tr!("Turn on camera"), None),
        _ if participant_count > 0 && has_active_call => {
            (tr!("{count, plural, one {Join video call (# participant)} other {Join video call (# participants)}}", count = participant_count), None)
        }
        Block::NotFriends => (tr!("Private calls are between friends"), None),
        Block::Account(gate) => (account_gate_reason(gate), None),
        Block::No if has_active_call => (tr!("Join video call"), None),
        Block::No => (tr!("Start video call"), hint()),
    };
    let on_click = move |_: MouseEvent| {
        if open_account_gate_flow(&block) {
        } else if is_in_call {
            let enable = !rx::untracked(|| local_voice_state().get_self_video());
            view::spawn(async move {
                if let Err(error) = set_camera_enabled(enable, None, true).await {
                    ui::commands::toast_commands::error(error.message);
                }
            });
        } else {
            enter_call(&block, id, has_active_call, CallKind::Video);
        }
    };
    jsx! {
        <ChannelHeaderIcon icon={VideoCameraIcon::ICON} label={label} tooltipHint={tooltip_hint} isSelected={self_video} onClick={on_click}
            disabled={is_disabled} aria-pressed={self_video}
            data-flx="channel.channel-header-components.call-buttons.video-call-button.channel-header-icon.click" />
    }
}
