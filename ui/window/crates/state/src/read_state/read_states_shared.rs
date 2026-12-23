// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/read_state/state/read_states/shared.ts

use crate::Message;
use base::wire::{self, When};
use base::{Id, Str};
use std::cmp::Ordering;
use std::future::Future;
use std::rc::Rc;

pub const ACK_BATCH_DELAY_MS: f64 = 3000.0;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct ReadStateAckRequestEntry {
    pub channel_id: Id,
    pub message_id: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mention_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manual: Option<bool>,
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct ReadStateAckResponse {
    pub read_states: Vec<wire::ReadState>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AckOptions {
    pub message_id: Option<Id>,
    pub local: bool,
    pub force: bool,
    pub is_explicit_user_action: bool,
    pub preserve_sticky_unread: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppliedAck {
    pub message_id: Id,
    pub had_mentions: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ArchivedReadState {
    pub ack_message_id: Option<Id>,
    pub acknowledged_pin_timestamp: f64,
}

/// Where the line "new messages" stands, for when a window is put back.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootStateUnreadBoundary {
    pub ack_message_id: Option<Id>,
    pub oldest_unread_message_id: Option<Id>,
    pub visual_unread_message_id: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootStateUnreadView {
    pub ack_message_id: Option<Id>,
    pub last_message_id: Id,
    pub unread_count: u32,
    pub estimated: bool,
    pub oldest_unread_message_id: Option<Id>,
}

/// A read state as the local copy of the account keeps it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SnapshotReadStateRow {
    pub ack_message_id: Option<Id>,
    pub ack_pin_timestamp: f64,
    pub mention_count: u32,
    pub server_version: Option<Str>,
    pub read_state_known: bool,
    pub last_message_id: Option<Id>,
    pub guild_id: Option<Id>,
}

/// Does work that nobody waits for. Tests have no event loop; there all of it is done at once.
pub(crate) fn in_background(work: impl Future<Output = ()> + 'static) {
    if cfg!(target_arch = "wasm32") {
        view::spawn(work);
    } else {
        let _ = Box::pin(work).as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop()));
    }
}

/// What the counting needs to know of the messages of a channel that are loaded.
#[derive(Clone, Debug, Default)]
pub struct LoadedMessages {
    /// `toArray()`, the oldest first.
    pub list: Vec<Rc<Message>>,
    /// What `forEachBuffered` goes through: those kept on both sides too.
    pub buffered: Vec<Rc<Message>>,
    pub has_more_before: bool,
    pub has_newest_messages: bool,
    pub jump_destination_id: Option<Id>,
}

#[cfg(test)]
thread_local! {
    pub(crate) static MESSAGES_IN_TEST: std::cell::RefCell<std::collections::HashMap<Id, LoadedMessages>> = Default::default();
}

// STUB
pub(crate) fn get_messages(channel_id: Id) -> LoadedMessages {
    get_messages_including_deferred(channel_id).unwrap_or_default()
}

// STUB
pub(crate) fn get_messages_including_deferred(_channel_id: Id) -> Option<LoadedMessages> {
    #[cfg(test)]
    return MESSAGES_IN_TEST.with_borrow(|all| all.get(&_channel_id).cloned());
    #[cfg(not(test))]
    None
}

// STUB
pub(crate) fn is_reconciling_seeded_window(_channel_id: Id) -> bool {
    false
}

/// 0 for none.
pub fn parse_timestamp(timestamp: Option<&When>) -> f64 {
    timestamp.map_or(0.0, |at| at.ms())
}

pub fn snowflake_timestamp(message_id: Option<Id>) -> f64 {
    message_id.map_or(0.0, Id::timestamp)
}

/// None is older than any.
pub fn compare_message_ids(a: Option<Id>, b: Option<Id>) -> Ordering {
    a.cmp(&b)
}

pub fn is_newer_message_id(a: Option<Id>, b: Option<Id>) -> bool {
    a > b
}

/// Equal when one of them is not a number.
pub fn compare_read_state_versions(a: Option<&str>, b: Option<&str>) -> Ordering {
    match (normalize_version(a), normalize_version(b)) {
        (Some(a), Some(b)) => a.len().cmp(&b.len()).then_with(|| a.cmp(b)),
        _ => Ordering::Equal,
    }
}

fn normalize_version(version: Option<&str>) -> Option<&str> {
    let version = version.filter(|version| !version.is_empty() && version.bytes().all(|b| b.is_ascii_digit()))?;
    let digits = version.trim_start_matches('0');
    Some(if digits.is_empty() { "0" } else { digits })
}

pub fn chunk_entries<T: Clone>(entries: &[T], size: usize) -> Vec<Vec<T>> {
    entries.chunks(size.max(1)).map(<[T]>::to_vec).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        for (a, b, expected) in [
            (Some("10"), Some("9"), Ordering::Greater),
            (Some("009"), Some("10"), Ordering::Less),
            (Some("000"), Some("0"), Ordering::Equal),
            (Some("5"), None, Ordering::Equal),
            (Some("x"), Some("5"), Ordering::Equal),
            (Some("5"), Some("007"), Ordering::Less),
        ] {
            assert_eq!(compare_read_state_versions(a, b), expected, "{a:?} {b:?}");
        }
    }

    #[test]
    fn no_id_is_the_oldest() {
        assert!(is_newer_message_id(Some(Id(1)), None) && !is_newer_message_id(None, None) && !is_newer_message_id(None, Some(Id(0))));
        assert_eq!(chunk_entries(&[1, 2, 3], 2), [vec![1, 2], vec![3]]);
    }
}
