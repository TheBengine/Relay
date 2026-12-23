// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_view/useCallHeaderState.ts

use crate::engine::connection::{connection, Place};
use std::rc::Rc;
use ::state::voice::call_initiator::call_initiator;
use ::state::voice::call_state::Call;
use ::state::{call_state, users, Channel};

/// What this person can do about the call of a private conversation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ControlsVariant {
    Hidden,
    InCall,
    Incoming,
    Connecting,
    Join,
}

#[derive(Clone)]
pub struct CallHeaderState {
    pub call: Option<Rc<Call>>,
    pub controls: ControlsVariant,
    /// This window is in it, not only another device.
    pub is_device_in_room: bool,
}
impl CallHeaderState {
    pub fn is_ongoing(&self) -> bool {
        self.controls != ControlsVariant::Hidden
    }
}

/// Followed while drawing.
pub fn call_header_state(channel: &Channel) -> CallHeaderState {
    let id = channel.id;
    let me = users().current_user_id();
    let call = call_state().get_call(id);
    let participants = if call.is_some() { call_state().get_participants(id) } else { Vec::new() };
    let initiated = call_initiator().has_initiated(id);
    let is_ongoing = call.as_ref().is_some_and(|call| !participants.is_empty() || !call.ringing.is_empty() || initiated);
    let own = connection().state();
    let is_here = own.place() == Some(Place { guild: channel.guild_id, channel: id });
    let is_device_in_room = is_here && own.connected;
    let controls = if !is_ongoing {
        ControlsVariant::Hidden
    } else if is_device_in_room {
        ControlsVariant::InCall
    } else if call_state().is_user_pending_ringing(id, me) && !initiated {
        ControlsVariant::Incoming
    } else if is_here && own.connecting {
        ControlsVariant::Connecting
    } else if me.is_some_and(|me| participants.contains(&me)) {
        ControlsVariant::InCall
    } else {
        ControlsVariant::Join
    };
    CallHeaderState { call, controls, is_device_in_room }
}
