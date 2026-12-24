// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/CallState.ts and CallStateMachine.ts

use crate::voice::call_initiator::call_initiator;
use crate::voice::voice_states::voice_states;
use base::{wire, Id, Str};
use rx::{batch, untracked, ObsMap};
use std::rc::Rc;

/// A call in a private conversation. Who rings and who takes part are sorted, each once.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub channel_id: Id,
    pub message_id: Option<Id>,
    pub region: Option<Str>,
    pub ringing: Vec<Id>,
    pub participants: Vec<Id>,
}

fn normalize_user_ids(ids: impl IntoIterator<Item = Id>) -> Vec<Id> {
    let mut ids: Vec<Id> = ids.into_iter().collect();
    ids.sort();
    ids.dedup();
    ids
}

fn participants_of(states: &wire::Field<Vec<wire::VoiceState>>) -> Vec<Id> {
    normalize_user_ids(states.value().into_iter().flatten().map(|state| state.user_id))
}

#[derive(Default)]
pub struct CallStateStore {
    calls: ObsMap<Id, Rc<Call>>,
}

impl CallStateStore {
    pub fn get_call(&self, channel: Id) -> Option<Rc<Call>> {
        self.calls.get(&channel)
    }

    pub fn get_active_calls(&self) -> Vec<Rc<Call>> {
        self.calls.values().into_iter().filter(|call| self.is_active(call)).collect()
    }

    fn is_active(&self, call: &Call) -> bool {
        !call.ringing.is_empty() || !call.participants.is_empty() || !self.get_participants(call.channel_id).is_empty()
    }

    pub fn has_active_call(&self, channel: Id) -> bool {
        self.get_call(channel).is_some_and(|call| self.is_active(&call))
    }

    pub fn get_participants(&self, channel: Id) -> Vec<Id> {
        normalize_user_ids(voice_states().get_all_voice_states_in_channel(None, channel).iter().map(|state| state.user_id))
    }

    /// Without `users` nobody rings any more.
    pub fn clear_pending_ringing(&self, channel: Id, users: Option<&[Id]>) {
        let Some(call) = untracked(|| self.get_call(channel)) else { return };
        let ringing = match users {
            Some(users) if !users.is_empty() => call.ringing.iter().copied().filter(|user| !users.contains(user)).collect(),
            _ => Vec::new(),
        };
        if ringing != call.ringing {
            self.calls.insert(channel, Rc::new(Call { ringing, ..(*call).clone() }));
        }
    }

    pub fn is_user_pending_ringing(&self, channel: Id, user: Option<Id>) -> bool {
        user.is_some_and(|user| self.get_call(channel).is_some_and(|call| call.ringing.contains(&user)))
    }

    pub fn handle_gateway_ready(&self) {
        batch(|| {
            for channel in untracked(|| self.calls.keys()) {
                self.clear_pending_ringing(channel, None);
            }
        });
    }

    /// A call began or changed.
    pub fn handle_call(&self, data: &wire::Call) {
        let known = untracked(|| self.get_call(data.channel_id));
        let message_id = data.message_id.cloned();
        let is_other = known.as_ref().is_some_and(|known| {
            known.message_id.zip(message_id).is_some_and(|(before, now)| before != now)
        });
        if is_other {
            call_initiator().clear_channel(data.channel_id);
        }
        let ringing = data.ringing.is_present().then(|| normalize_user_ids(data.ringing.value().into_iter().flatten().copied()));
        let participants = data.voice_states.is_present().then(|| participants_of(&data.voice_states));
        let call = match known.filter(|_| !is_other) {
            Some(known) => Call {
                channel_id: known.channel_id,
                message_id: if data.message_id.is_present() { message_id } else { known.message_id },
                region: if data.region.is_present() { data.region.cloned() } else { known.region.clone() },
                ringing: ringing.unwrap_or_else(|| known.ringing.clone()),
                participants: participants.unwrap_or_else(|| known.participants.clone()),
            },
            None => Call {
                channel_id: data.channel_id,
                message_id,
                region: data.region.cloned(),
                ringing: ringing.unwrap_or_default(),
                participants: participants.unwrap_or_default(),
            },
        };
        self.calls.insert(data.channel_id, Rc::new(call));
    }

    pub fn handle_call_delete(&self, channel: Id) {
        call_initiator().clear_channel(channel);
        self.calls.remove(&channel);
    }

    pub fn handle_call_participants(&self, channel: Id, participants: &[Id]) {
        let Some(call) = untracked(|| self.get_call(channel)) else { return };
        let participants = normalize_user_ids(participants.iter().copied());
        if participants != call.participants {
            self.calls.insert(channel, Rc::new(Call { participants, ..(*call).clone() }));
        }
    }
}

pub fn start() {
    crate::app::resettable_states::register("CallState", || call_state().calls.clear());
}

rx::store!(pub fn call_state() -> CallStateStore = CallStateStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    fn call(text: &str) -> wire::Call {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn rings_until_nobody_does() {
        let store = CallStateStore::default();
        let at = Id(10);
        store.handle_call(&call(r#"{"channel_id":"10","message_id":"1","ringing":["6","5","6"]}"#));
        assert_eq!(store.get_call(at).unwrap().ringing, [Id(5), Id(6)]);
        assert!(store.has_active_call(at) && store.is_user_pending_ringing(at, Some(Id(5))));
        store.handle_call(&call(r#"{"channel_id":"10","region":"x"}"#));
        assert_eq!(store.get_call(at).unwrap().ringing.len(), 2, "what is not said stays");
        store.clear_pending_ringing(at, Some(&[Id(5)]));
        assert!(!store.is_user_pending_ringing(at, Some(Id(5))) && store.has_active_call(at));
        store.handle_gateway_ready();
        assert!(!store.has_active_call(at) && store.get_call(at).is_some());
        call_initiator().mark_initiated(at, &[Id(6)]);
        store.handle_call(&call(r#"{"channel_id":"10","message_id":"2","ringing":["7"]}"#));
        assert!(call_initiator().get_initiated_recipients(at).is_empty(), "another call");
        store.handle_call_delete(at);
        assert!(store.get_call(at).is_none());
    }
}
