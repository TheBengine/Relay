// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/commands/CallCommands.ts

use crate::engine::connection::{connection, DisconnectReason};
use crate::engine::media_engine::{media_engine, ConnectOptions};
use base::constants::api_error_codes::api_error_codes;
use base::Id;
use host::http;
use host::log::Logger;
use rx::{untracked, Disposer};
use serde::Deserialize;
use serde_json::{json, Value};
use ::state::app::endpoints;
use ::state::{call_initiator, call_state, channels, sound, users};
use std::cell::RefCell;
use ui::dialogs::alerts::show_dm_action_error_modal;

const LOGGER: Logger = Logger::new("CallCommands");

struct PendingRing {
    channel: Id,
    recipients: Vec<Id>,
    _waiting: Option<Disposer>,
}
thread_local! { static PENDING_RING: RefCell<Option<PendingRing>> = const { RefCell::new(None) }; }

#[derive(Clone, Debug, Default, Deserialize)]
pub struct CallEligibility {
    #[serde(default)]
    pub ringable: bool,
    /// Already in a call: the server would refuse, after this person had left the room they are in.
    #[serde(default)]
    pub busy: bool,
}

pub async fn check_call_eligibility(channel: Id) -> Result<CallEligibility, http::Error> {
    let answer = http::get(endpoints::channel_call(channel)).send::<Option<CallEligibility>>().await?;
    Ok(answer.unwrap_or_default())
}

fn recipients_body(recipients: Option<&[Id]>) -> Value {
    recipients.map_or(json!({}), |recipients| json!({ "recipients": recipients }))
}
pub async fn ring_participants(channel: Id, recipients: Option<Vec<Id>>) -> Result<(), http::Error> {
    http::post(endpoints::channel_call_ring(channel)).json(&recipients_body(recipients.as_deref())).send().await
}
pub async fn stop_ringing_participants(channel: Id, recipients: Option<Vec<Id>>) -> Result<(), http::Error> {
    http::post(endpoints::channel_call_stop_ringing(channel)).json(&recipients_body(recipients.as_deref())).send().await
}
fn stop_ringing(channel: Id, recipients: Option<Vec<Id>>) {
    view::spawn(async move {
        if let Err(error) = stop_ringing_participants(channel, recipients).await {
            LOGGER.error(format!("could not stop the ringing: {error}"));
        }
    });
}

/// The others ring once the own connection stands.
fn setup_pending_ring(channel: Id, recipients: Vec<Id>) {
    PENDING_RING.set(Some(PendingRing { channel, recipients, _waiting: None }));
    let waiting = rx::when(
        move || {
            let call = connection().state();
            call.connected && call.channel == Some(channel)
        },
        move || {
            let pending = PENDING_RING.with_borrow_mut(|ring| ring.take_if(|ring| ring.channel == channel));
            let Some(pending) = pending else { return };
            view::spawn(async move {
                let Err(error) = ring_participants(channel, Some(pending.recipients)).await else { return };
                if error.code.as_deref() == Some(api_error_codes::NEW_CONVERSATIONS_LIMITED) {
                    show_dm_action_error_modal(error.code.as_deref(), error.message.clone());
                    leave_call(channel);
                } else {
                    LOGGER.error(format!("could not ring: {error}"));
                }
            });
        },
    );
    PENDING_RING.with_borrow_mut(|ring| {
        if let Some(ring) = ring {
            ring._waiting = Some(waiting);
        }
    });
}

pub fn start_call(channel: Id, silent: bool) {
    let Some(me) = untracked(|| users().current_user_id()) else { return };
    let recipients: Vec<Id> = untracked(|| channels().get_channel(channel))
        .map(|channel| channel.recipient_ids.iter().copied().filter(|id| *id != me).collect())
        .unwrap_or_default();
    call_initiator().mark_initiated(channel, &recipients);
    setup_pending_ring(channel, if silent { Vec::new() } else { recipients });
    media_engine().connect_to_voice_channel(None, channel, ConnectOptions::default());
}

pub fn join_call(channel: Id) {
    let Some(me) = untracked(|| users().current_user_id()) else { return };
    call_state().clear_pending_ringing(channel, Some(&[me]));
    sound().stop_incoming_ring();
    media_engine().connect_to_voice_channel(None, channel, ConnectOptions::default());
}

pub fn leave_call(channel: Id) {
    if untracked(|| users().current_user_id()).is_none() {
        return;
    }
    let pending = PENDING_RING.with_borrow_mut(|ring| ring.take_if(|ring| ring.channel == channel));
    drop(pending);
    sound().stop_incoming_ring();
    let to_stop: Vec<Id> = untracked(|| {
        let ringing = call_state().get_call(channel).map(|call| call.ringing.clone()).unwrap_or_default();
        let initiated = call_initiator().get_initiated_recipients(channel);
        ringing.into_iter().filter(|user| initiated.is_empty() || initiated.contains(user)).collect()
    });
    if !to_stop.is_empty() {
        stop_ringing(channel, Some(to_stop));
    }
    call_initiator().clear_channel(channel);
    media_engine().disconnect_from_voice_channel(DisconnectReason::User);
}

pub fn reject_call(channel: Id) {
    let Some(me) = untracked(|| users().current_user_id()) else { return };
    call_state().clear_pending_ringing(channel, Some(&[me]));
    if untracked(|| connection().channel()) == Some(channel) {
        media_engine().disconnect_from_voice_channel(DisconnectReason::User);
    }
    stop_ringing(channel, None);
    call_initiator().clear_channel(channel);
}

pub fn ignore_call(channel: Id) {
    let Some(me) = untracked(|| users().current_user_id()) else { return };
    call_state().clear_pending_ringing(channel, Some(&[me]));
    stop_ringing(channel, Some(vec![me]));
}
