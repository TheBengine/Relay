//! A call on the phone: the microphone's permission, where the sound goes,
//! that Android lets the call run on with the screen off, and somebody who
//! calls. The app does all of it (`Sound.kt`, `CallService.kt`, `Ringing.kt`).
use crate::audio_settings::AudioDevices;
use relay_protocol::{Bootstrap, PrivateCall};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, Ordering};

/// What the person said about the microphone since the sound engine looked.
static ANSWER: AtomicU8 = AtomicU8::new(NONE);
const NONE: u8 = 0;
const ALLOWED: u8 = 1;
const REFUSED: u8 = 2;

/// The question is on the screen; not a fault to tell anybody about.
pub(crate) const ASKING: &str = "Relay is asking for the microphone.";
const NOT_ALLOWED: &str =
    "Relay may not use the microphone, so nobody can hear you. Allow it in the phone's settings, under Apps, Relay, Permissions.";

/// Whether the microphone may be opened. Asks the person if nobody has yet,
/// and does not wait for the answer: the others can be heard meanwhile.
pub(crate) fn microphone() -> Result<(), String> {
    match phone::ask("microphone", Value::Null) {
        Some(Value::Bool(true)) => Ok(()),
        Some(Value::String(_)) => Err(ASKING.into()),
        _ => Err(NOT_ALLOWED.into()),
    }
}

pub(super) fn microphone_answered(allowed: bool) {
    ANSWER.store(if allowed { ALLOWED } else { REFUSED }, Ordering::Release);
}

/// The answer, once: open the microphone now, or say why nobody hears it.
pub(crate) fn take_microphone_answer() -> Option<Result<(), String>> {
    match ANSWER.swap(NONE, Ordering::AcqRel) {
        ALLOWED => Some(Ok(())),
        REFUSED => Some(Err(NOT_ALLOWED.into())),
        _ => None,
    }
}

/// The phone's ways to play a call. The microphone follows: a headset's with
/// the headset, else the phone's own.
pub(crate) fn devices() -> AudioDevices {
    let answer = phone::ask("routes", Value::Null).unwrap_or_default();
    let (mut labels, mut outputs, mut bluetooth) = (BTreeMap::new(), Vec::new(), Vec::new());
    for route in answer["all"].as_array().into_iter().flatten() {
        let (Some(id), Some(label)) = (route["id"].as_str(), route["label"].as_str()) else {
            continue;
        };
        labels.insert(id.to_owned(), label.to_owned());
        outputs.push(id.to_owned());
        if route["bluetooth"] == true {
            bluetooth.push(id.to_owned());
        }
    }
    AudioDevices {
        bluetooth: bluetooth.into_iter().collect(),
        labels,
        inputs: Vec::new(),
        outputs,
        default_input: None,
        default_output: None,
    }
}

/// The way in use, or the one a call would use.
pub(crate) fn route() -> Option<String> {
    phone::ask("routes", Value::Null)?["now"].as_str().map(str::to_owned)
}

/// The person chose a way; `None` lets the phone choose.
pub(crate) fn choose(route: Option<String>) {
    super::tell("route", json!(route));
}

thread_local! {
    // Both belong to the bridge's thread.
    static CALL: RefCell<Value> = const { RefCell::new(Value::Null) };
    static RINGS: RefCell<BTreeMap<String, Vec<Value>>> = const { RefCell::new(BTreeMap::new()) };
}

/// The call the person is in or enters: `name`, whether it is between `two`,
/// and whether the camera is on. Null when it is over.
pub(crate) fn during(call: Value) {
    CALL.with(|last| {
        if *last.borrow() == call {
            return;
        }
        cpal::IN_CALL.store(!call.is_null(), Ordering::Release);
        super::tell("call", call.clone());
        *last.borrow_mut() = call;
    });
}

pub(crate) fn name(bootstrap: &Bootstrap, id: &str) -> String {
    let name = bootstrap.members.iter().find(|user| user.id == id).map(|user| {
        let shown = user.profile.display_name.trim();
        if shown.is_empty() { user.username.clone() } else { shown.to_owned() }
    });
    plain(&name.unwrap_or_else(|| "Somebody".into()), 60)
}

/// What the ongoing call is named after: the other person, or the room.
pub(crate) fn place(bootstrap: &Bootstrap, channel: &str) -> (String, bool) {
    let own = bootstrap.user.id.as_str();
    if let Some(call) = bootstrap.social.calls.iter().find(|call| call.channel_id == channel) {
        let peer = if call.caller_id == own { &call.recipient_id } else { &call.caller_id };
        return (name(bootstrap, peer), true);
    }
    let room = bootstrap.channels.iter().find(|room| room.id == channel);
    (plain(room.map_or("Voice", |room| &room.name), 60), false)
}

fn rings(call: &PrivateCall, own: &str, now: u64) -> bool {
    call.state == "ringing" && call.recipient_id == own && call.expires_at > now
}

/// Who calls on this server now. The app shows and rings; it stops when the
/// caller is gone from the list, whatever the reason is.
pub(crate) fn ringing(server: &str, bootstrap: &Bootstrap, now: u64, quiet: bool) {
    let own = bootstrap.user.id.as_str();
    let calls = bootstrap.social.calls.iter().filter(|call| rings(call, own, now));
    let calls: Vec<Value> = calls
        .map(|call| {
            json!({
                "id": call.id,
                "name": name(bootstrap, &call.caller_id),
                "server": server,
                "peer": call.caller_id,
                "quiet": quiet,
                "seconds": call.expires_at - now,
            })
        })
        .collect();
    RINGS.with(|all| {
        let mut all = all.borrow_mut();
        let ids = |calls: &[Value]| calls.iter().map(|call| call["id"].clone()).collect::<Vec<_>>();
        if ids(all.get(server).map_or(&[], Vec::as_slice)) == ids(&calls) {
            return;
        }
        all.insert(server.to_owned(), calls);
        super::tell("ringing", all.values().flatten().cloned().collect());
    });
}

fn plain(text: &str, longest: usize) -> String {
    text.chars().filter(|c| !c.is_control() || *c == '\n').take(longest).collect()
}
