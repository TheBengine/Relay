// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/voice/RelayVoiceMemberMenuItems.tsx

use crate::relay::call_state::relay_call_state;
use base::{tr, Id};
use host::log::Logger;
use ::state::slots::OPEN_RELAY_SQUADS;
use ::state::users;
use ui::action_menu::{CheckboxItem, MenuGroup, MenuItem};
use view::prelude::*;

const LOGGER: Logger = Logger::new("RelayVoiceMemberMenu");

fn whisper(targets: Vec<Id>) {
    view::spawn(async move {
        if let Err(error) = relay_call_state().whisper_to(&targets).await {
            LOGGER.warn(format!("call.setWhisperTargets: {error}"));
        }
    });
}

/// `room`: everybody in this voice room, for "Shout to this room".
#[component]
pub fn RelayVoiceMemberMenuItems(user: Id, room: Vec<Id>, on_close: Callback) -> Node {
    let call = relay_call_state();
    let me = users().current_user_id();
    if !call.in_call() || me == Some(user) {
        return Node::Empty;
    }
    let state = call.whisper();
    let key: Str = if state.key.is_empty() { "F8".into() } else { state.key.clone() };
    let prioritize = move |on: bool| {
        view::spawn(async move {
            if let Err(error) = relay_call_state().set_priority(user, on).await {
                LOGGER.warn(format!("call.setPriority: {error}"));
            }
        });
    };
    let to = |targets: Vec<Id>| {
        with!((on_close) move || {
            whisper(targets.clone());
            on_close.run();
        })
    };
    let mut others: Vec<Id> = Vec::new();
    for id in room {
        if me != Some(id) && !others.contains(&id) {
            others.push(id);
        }
    }
    let squads = with!((on_close) move || {
        on_close.run();
        OPEN_RELAY_SQUADS.call(Some(user));
    });
    jsx! {
        <MenuGroup>
            <CheckboxItem checked={call.is_priority(user)} onCheckedChange={prioritize}>{tr!("Priority speaker")}</CheckboxItem>
            {state.enabled.then(|| jsx! {
                <MenuItem onClick={to(vec![user])}>{tr!("Whisper to this person - hold {key}", key = key.clone())}</MenuItem>
            })}
            {state.enabled.then(|| jsx! {
                <MenuItem onClick={to(others)}>{tr!("Shout to this room - hold {key}", key = key.clone())}</MenuItem>
            })}
            {(state.enabled && call.is_whisper_target(user)).then(|| jsx! {
                <MenuItem onClick={to(Vec::new())}>{tr!("Stop whispering")}</MenuItem>
            })}
            <MenuItem onClick={squads}>{tr!("Squads…")}</MenuItem>
        </MenuGroup>
    }
}
