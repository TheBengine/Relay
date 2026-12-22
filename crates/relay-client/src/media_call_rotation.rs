//! Changing a running voice call's keys without restarting its audio.
//!
//! The rules for which epoch is sent and accepted live in
//! `call_key_schedule`; this file applies them to the voice packet cipher and
//! carries key changes from the interface to the voice thread.
use super::*;
use crate::call_key_schedule::{Change, KeySchedule};

/// What the network worker confirmed about the running call's keys.
pub(crate) enum CallKeyChange {
    /// New confirmed keys. `immediate` when a member left: older keys are
    /// dropped at once in both directions.
    Rotate {
        keys: Arc<CallKeys>,
        immediate: bool,
    },
    /// The membership is in doubt. Send and accept nothing until new keys.
    Hold,
}

/// Key changes on their way to the voice thread. Each entry names the voice
/// session it was made for, so a change can never reach an earlier or later
/// session of the audio engine.
#[derive(Default)]
pub(super) struct Mailbox {
    waiting: AtomicBool,
    queue: Mutex<Vec<(Arc<AtomicBool>, CallKeyChange)>>,
}
impl Mailbox {
    pub(super) fn push(&self, session: &Arc<AtomicBool>, change: CallKeyChange) -> bool {
        let Ok(mut queue) = self.queue.lock() else {
            return false;
        };
        // Stopped sessions never read their entries again.
        queue.retain(|(owner, _)| !owner.load(Ordering::Acquire));
        if queue.len() >= 16 {
            return false;
        }
        queue.push((session.clone(), change));
        self.waiting.store(true, Ordering::Release);
        true
    }
    fn take(&self, session: &Arc<AtomicBool>) -> Vec<CallKeyChange> {
        // One atomic read per voice loop turn while nothing is waiting.
        if !self.waiting.load(Ordering::Acquire) {
            return Vec::new();
        }
        let Ok(mut queue) = self.queue.lock() else {
            return Vec::new();
        };
        let mut mine = Vec::new();
        let mut rest = Vec::new();
        for (owner, change) in queue.drain(..) {
            if Arc::ptr_eq(&owner, session) {
                mine.push(change);
            } else if !owner.load(Ordering::Acquire) {
                rest.push((owner, change));
            }
        }
        self.waiting.store(!rest.is_empty(), Ordering::Release);
        *queue = rest;
        mine
    }
}

/// Present on a call cipher from its first key change on.
pub(super) struct Rotation {
    schedule: KeySchedule,
    /// Keys of every epoch the schedule still accepts, the sending one included.
    epochs: Vec<Arc<CallKeys>>,
}
impl Rotation {
    pub(super) fn held(&self) -> bool {
        self.schedule.held()
    }
    pub(super) fn receive(&self, epoch: u64) -> Option<&CallKeys> {
        if !self.schedule.accepts(epoch) {
            return None;
        }
        self.epochs
            .iter()
            .find(|keys| keys.epoch == epoch)
            .map(|keys| &**keys)
    }
}

/// A sender keeps its nonce prefix and its packet numbers across a key change.
/// Carry each member's current stream into the new epoch, so the first packet
/// under the new keys continues that stream instead of resetting its playback,
/// and an earlier, retired stream of the same member stays rejected.
fn continue_streams(from: &CallKeys, to: &CallKeys) {
    if std::ptr::eq(from, to) {
        return;
    }
    let to_members = &to.sender_keys;
    let (Ok(from), Ok(mut to)) = (from.voice_replay.lock(), to.voice_replay.lock()) else {
        return;
    };
    for (user, prefix) in &from.active_prefix {
        if to_members.contains_key(user) && !to.active_prefix.contains_key(user) {
            if let Some(window) = from.replay.get(&(user.clone(), *prefix)) {
                to.replay.entry((user.clone(), *prefix)).or_insert(ReplayWindow {
                    highest: window.highest,
                    mask: window.mask,
                });
                to.active_prefix.insert(user.clone(), *prefix);
            }
        }
    }
}

impl CallCipher {
    fn same_call(&self, keys: &CallKeys) -> bool {
        keys.group_id == self.keys.group_id
            && keys.scope == self.keys.scope
            && keys.local_user_id == self.keys.local_user_id
            && keys.local_device_id == self.keys.local_device_id
            && validate_call_keys(keys).is_ok()
    }
    fn apply_changes(&mut self, changes: Vec<Change>, incoming: Option<&Arc<CallKeys>>) {
        let Some(rotation) = self.rotation.as_mut() else {
            return;
        };
        // Taken before any epoch is forgotten: a leave drops the old epoch
        // first, and the remaining members' streams still continue.
        let previous = rotation.epochs.iter().max_by_key(|k| k.epoch).cloned();
        for change in changes {
            match change {
                Change::Accept(epoch) => {
                    if let Some(keys) = incoming.filter(|keys| keys.epoch == epoch) {
                        if let Some(previous) = &previous {
                            continue_streams(previous, keys);
                        }
                        rotation.epochs.push(keys.clone());
                    }
                }
                Change::SendWith(epoch) => {
                    if let Some(keys) = rotation.epochs.iter().find(|k| k.epoch == epoch) {
                        self.keys = keys.clone();
                    }
                }
                Change::Forget(epoch) => rotation.epochs.retain(|keys| keys.epoch != epoch),
                Change::StopSending => {}
            }
        }
    }
    pub(super) fn change_keys(&mut self, change: CallKeyChange, now: Instant) {
        let epoch = self.keys.epoch;
        let rotation = self.rotation.get_or_insert_with(|| {
            Box::new(Rotation {
                schedule: KeySchedule::new(epoch),
                epochs: vec![self.keys.clone()],
            })
        });
        match change {
            CallKeyChange::Hold => {
                rotation.schedule.hold();
            }
            CallKeyChange::Rotate { keys, immediate } => {
                // Keys of another conversation, account or device are never
                // installed into a running call.
                if !self.same_call(&keys) {
                    return;
                }
                let rotation = self.rotation.as_mut().unwrap();
                let changes = rotation.schedule.rotate(keys.epoch, immediate, now);
                self.apply_changes(changes, Some(&keys));
            }
        }
    }
    pub(super) fn service_key_changes(
        &mut self,
        mailbox: &Mailbox,
        session: &Arc<AtomicBool>,
        now: Instant,
    ) {
        for change in mailbox.take(session) {
            self.change_keys(change, now);
        }
        if let Some(rotation) = self.rotation.as_mut() {
            if rotation.schedule.next_deadline().is_some_and(|at| now >= at) {
                let changes = rotation.schedule.poll(now);
                self.apply_changes(changes, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::call_key_schedule::{RETIRE_DELAY, SEND_SWITCH_DELAY};

    /// Keys of the same call at another epoch, with its own key bytes.
    fn keys_at(local: &str, epoch: u64, members: &[&str]) -> Arc<CallKeys> {
        let sender_keys = members
            .iter()
            .map(|user| {
                let byte = (epoch as u8).wrapping_mul(17).wrapping_add(user.len() as u8);
                (
                    (*user).to_owned(),
                    crate::e2ee::SenderKeys {
                        device_id: format!("device-{user}"),
                        opus: zeroize::Zeroizing::new([byte; 32]),
                        rtc: zeroize::Zeroizing::new([byte.wrapping_add(1); 32]),
                    },
                )
            })
            .collect();
        Arc::new(CallKeys {
            group_id: "owned-call-fixture".into(),
            scope: "owned-room".into(),
            epoch,
            local_user_id: local.into(),
            local_device_id: format!("device-{local}"),
            sender_keys,
            voice_replay: Mutex::default(),
        })
    }
    fn rotate(cipher: &mut CallCipher, keys: Arc<CallKeys>, immediate: bool, now: Instant) {
        cipher.change_keys(CallKeyChange::Rotate { keys, immediate }, now);
    }
    fn tick(cipher: &mut CallCipher, now: Instant) {
        cipher.service_key_changes(&Mailbox::default(), &Arc::new(AtomicBool::new(false)), now);
    }
    const PAIR: [&str; 2] = ["local", "remote"];
    const TRIO: [&str; 3] = ["local", "remote", "guest"];

    #[test]
    fn a_join_keeps_both_directions_running_and_one_continuous_stream() {
        let start = Instant::now();
        let mut sender = CallCipher::new(keys_at("remote", 7, &PAIR)).unwrap();
        let mut receiver = CallCipher::new(keys_at("local", 7, &PAIR)).unwrap();
        let first = receiver.open(&sender.seal(1, 1, 0, false, &[1; 20]).unwrap()).unwrap();
        assert!(first.new_stream);

        // The receiver learns the new keys first. The sender is still on epoch 7.
        rotate(&mut receiver, keys_at("local", 8, &TRIO), false, start);
        let second = receiver.open(&sender.seal(1, 2, 0, false, &[2; 20]).unwrap()).unwrap();
        assert!(!second.new_stream);

        // The sender learns them, keeps sending epoch 7 during the overlap, then moves.
        rotate(&mut sender, keys_at("remote", 8, &TRIO), false, start);
        let overlap = sender.seal(1, 3, 0, false, &[3; 20]).unwrap();
        assert_eq!(u64::from_le_bytes(overlap[26..34].try_into().unwrap()), 7);
        assert!(receiver.open(&overlap).is_some());
        tick(&mut sender, start + SEND_SWITCH_DELAY);
        let moved = sender.seal(1, 4, 0, false, &[4; 20]).unwrap();
        assert_eq!(u64::from_le_bytes(moved[26..34].try_into().unwrap()), 8);
        let frame = receiver.open(&moved).unwrap();
        assert_eq!(frame.opus, vec![4; 20]);
        assert!(!frame.new_stream, "the speaker must not be reset by a key change");
        // Replays stay rejected under either epoch.
        assert!(receiver.open(&overlap).is_none());
        assert!(receiver.open(&moved).is_none());

        // A late packet of the old epoch still plays until that epoch is retired.
        let late = CallCipher {
            keys: keys_at("remote", 7, &PAIR),
            nonce_prefix: sender.nonce_prefix,
            rotation: None,
        }
        .seal(1, 5, 0, false, &[5; 20])
        .unwrap();
        tick(&mut receiver, start + SEND_SWITCH_DELAY);
        assert!(receiver.open(&late).is_some());
        tick(&mut receiver, start + SEND_SWITCH_DELAY + RETIRE_DELAY);
        let later = CallCipher {
            keys: keys_at("remote", 7, &PAIR),
            nonce_prefix: sender.nonce_prefix,
            rotation: None,
        }
        .seal(1, 6, 0, false, &[6; 20])
        .unwrap();
        assert!(receiver.open(&later).is_none(), "a retired epoch is gone");
    }

    #[test]
    fn a_leave_stops_both_directions_until_new_keys_and_then_refuses_the_old_ones() {
        let now = Instant::now();
        let mut leaver = CallCipher::new(keys_at("guest", 7, &TRIO)).unwrap();
        let mut sender = CallCipher::new(keys_at("remote", 7, &TRIO)).unwrap();
        let mut receiver = CallCipher::new(keys_at("local", 7, &TRIO)).unwrap();
        assert!(receiver.open(&sender.seal(1, 1, 0, false, &[1; 20]).unwrap()).is_some());

        receiver.change_keys(CallKeyChange::Hold, now);
        sender.change_keys(CallKeyChange::Hold, now);
        assert!(sender.seal(1, 2, 0, false, &[2; 20]).is_none(), "nothing is sent while held");
        let from_leaver = leaver.seal(1, 1, 0, false, &[9; 20]).unwrap();
        assert!(receiver.open(&from_leaver).is_none(), "nothing is accepted while held");

        rotate(&mut receiver, keys_at("local", 8, &PAIR), true, now);
        rotate(&mut sender, keys_at("remote", 8, &PAIR), true, now);
        let fresh = sender.seal(1, 3, 0, false, &[3; 20]).unwrap();
        assert_eq!(u64::from_le_bytes(fresh[26..34].try_into().unwrap()), 8);
        let frame = receiver.open(&fresh).unwrap();
        assert!(!frame.new_stream);
        // The member who left still holds every epoch 7 key. None of it is accepted.
        assert!(receiver.open(&leaver.seal(1, 2, 0, false, &[9; 20]).unwrap()).is_none());
        let forged = CallCipher {
            keys: keys_at("remote", 7, &TRIO),
            nonce_prefix: sender.nonce_prefix,
            rotation: None,
        }
        .seal(1, 4, 0, false, &[9; 20])
        .unwrap();
        assert!(receiver.open(&forged).is_none());
        // And the leaver cannot open what is sent now.
        assert!(leaver.open(&fresh).is_none());
    }

    #[test]
    fn a_new_member_is_heard_as_soon_as_the_keys_that_include_them_arrive() {
        let now = Instant::now();
        let mut receiver = CallCipher::new(keys_at("local", 7, &PAIR)).unwrap();
        let mut guest = CallCipher::new(keys_at("guest", 8, &TRIO)).unwrap();
        let hello = guest.seal(2, 1, 0, false, &[5; 20]).unwrap();
        assert!(receiver.open(&hello).is_none(), "epoch 8 is unknown before the key change");
        rotate(&mut receiver, keys_at("local", 8, &TRIO), false, now);
        let frame = receiver.open(&hello).unwrap();
        assert_eq!(frame.user_id, "guest");
        // The guest never held epoch 7 and cannot open what is still sent with it.
        let old = receiver.seal(3, 1, 0, false, &[6; 20]).unwrap();
        assert_eq!(u64::from_le_bytes(old[26..34].try_into().unwrap()), 7);
        assert!(guest.open(&old).is_none());
    }

    #[test]
    fn keys_of_another_call_account_or_device_are_never_installed() {
        let now = Instant::now();
        let mut cipher = CallCipher::new(keys_at("local", 7, &PAIR)).unwrap();
        let mut other_group = keys_at("local", 8, &PAIR);
        Arc::get_mut(&mut other_group).unwrap().group_id = "another-call".into();
        let mut other_scope = keys_at("local", 8, &PAIR);
        Arc::get_mut(&mut other_scope).unwrap().scope = "another-room".into();
        let other_account = keys_at("remote", 8, &PAIR);
        let mut other_device = keys_at("local", 8, &PAIR);
        {
            let keys = Arc::get_mut(&mut other_device).unwrap();
            keys.local_device_id = "device-other".into();
            keys.sender_keys.get_mut("local").unwrap().device_id = "device-other".into();
        }
        for keys in [other_group, other_scope, other_account, other_device] {
            rotate(&mut cipher, keys, true, now);
            assert_eq!(cipher.keys.epoch, 7);
            assert!(cipher.rotation.as_ref().unwrap().receive(8).is_none());
        }
    }

    #[test]
    fn a_key_change_reaches_only_the_voice_session_it_was_made_for() {
        let mailbox = Mailbox::default();
        let old = Arc::new(AtomicBool::new(false));
        let current = Arc::new(AtomicBool::new(false));
        assert!(mailbox.push(&old, CallKeyChange::Hold));
        assert!(mailbox.push(&current, CallKeyChange::Hold));
        let mut cipher = CallCipher::new(keys_at("local", 7, &PAIR)).unwrap();
        cipher.service_key_changes(&mailbox, &current, Instant::now());
        assert!(cipher.rotation.as_ref().is_some_and(|r| r.held()));
        // The other session's entry is still there for it, and is dropped once it stops.
        assert!(mailbox.waiting.load(Ordering::Acquire));
        let mut other = CallCipher::new(keys_at("local", 7, &PAIR)).unwrap();
        other.service_key_changes(&mailbox, &Arc::new(AtomicBool::new(false)), Instant::now());
        assert!(other.rotation.is_none());
        old.store(true, Ordering::Release);
        assert!(mailbox.push(&current, CallKeyChange::Hold));
        assert_eq!(mailbox.queue.lock().unwrap().len(), 1);
    }
}
