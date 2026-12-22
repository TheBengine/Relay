//! When a running call may use which call-key epoch.
//!
//! A call's keys change whenever someone joins or leaves. Voice and video keep
//! running across that change, so each side needs the same answer to three
//! questions: which epoch do I send with, which epochs do I still accept, and
//! when do I forget an old one. This module is that answer and nothing else:
//! it holds no key material and does no I/O, so both the voice cipher and the
//! video key ring apply the same tested rules.
//!
//! Two kinds of change exist.
//!
//! * Someone joined (`immediate == false`). Everyone who held the old keys is
//!   still in the call, so the old epoch stays usable for a short overlap. New
//!   keys are accepted at once; sending moves to them a moment later, when the
//!   other members have normally received them too.
//! * Someone left, or the change cannot be told apart from that
//!   (`immediate == true`, usually after [`KeySchedule::hold`]). The old epoch
//!   is dropped at once in both directions. Nothing is sent or accepted between
//!   the hold and the new keys.
use std::time::{Duration, Instant};

/// How long sending stays on the old epoch after new keys arrive for a join.
pub(crate) const SEND_SWITCH_DELAY: Duration = Duration::from_millis(1500);
/// How long an old epoch is still accepted after sending left it (joins only).
pub(crate) const RETIRE_DELAY: Duration = Duration::from_secs(10);
/// Epochs kept at once. A join normally produces two epochs a few seconds apart.
pub(crate) const MAX_EPOCHS: usize = 4;

/// Video keeps one key per member and epoch in a small ring. Slot 0 never
/// holds a key: a sender pointed at it sends nothing, which is how a held call
/// and a not yet configured sender stay silent.
#[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
pub(crate) const VIDEO_KEY_SLOTS: i32 = 16;
#[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
pub(crate) const EMPTY_VIDEO_SLOT: i32 = 0;
/// The ring slot of an epoch. Every app derives the same slot, and epochs
/// that can be in use together (at most `MAX_EPOCHS` consecutive ones)
/// never share one.
#[cfg_attr(not(feature = "native-rtc"), allow(dead_code))]
pub(crate) fn video_slot(epoch: u64) -> i32 {
    1 + (epoch % (VIDEO_KEY_SLOTS as u64 - 1)) as i32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    /// Start accepting media under this epoch.
    Accept(u64),
    /// Send with this epoch from now on.
    SendWith(u64),
    /// Send nothing until the next `SendWith`.
    StopSending,
    /// Drop this epoch's keys. Nothing is accepted under it again.
    Forget(u64),
}

#[derive(Debug)]
pub(crate) struct KeySchedule {
    send: u64,
    next: Option<(u64, Instant)>,
    /// Accepted epochs, oldest first, with the time each is forgotten.
    accepted: Vec<(u64, Option<Instant>)>,
    held: bool,
}

impl KeySchedule {
    pub(crate) fn new(epoch: u64) -> Self {
        Self {
            send: epoch,
            next: None,
            accepted: vec![(epoch, None)],
            held: false,
        }
    }
    /// The epoch to send with, or `None` while the call is held.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn send_epoch(&self) -> Option<u64> {
        (!self.held).then_some(self.send)
    }
    pub(crate) fn accepts(&self, epoch: u64) -> bool {
        !self.held && self.accepted.iter().any(|(known, _)| *known == epoch)
    }
    pub(crate) fn held(&self) -> bool {
        self.held
    }
    fn newest(&self) -> u64 {
        self.accepted
            .iter()
            .map(|(epoch, _)| *epoch)
            .max()
            .unwrap_or(self.send)
    }
    /// The next time [`Self::poll`] has work.
    pub(crate) fn next_deadline(&self) -> Option<Instant> {
        self.accepted
            .iter()
            .filter_map(|(_, retire)| *retire)
            .chain(self.next.map(|(_, at)| at))
            .min()
    }
    /// A member left or the membership is in doubt: stop both directions until
    /// keys arrive that the worker has confirmed.
    pub(crate) fn hold(&mut self) -> Vec<Change> {
        if self.held {
            return Vec::new();
        }
        self.held = true;
        self.next = None;
        vec![Change::StopSending]
    }
    /// New confirmed keys. An epoch older than the newest known one is ignored:
    /// the key manager only ever moves forward.
    pub(crate) fn rotate(&mut self, epoch: u64, immediate: bool, now: Instant) -> Vec<Change> {
        if epoch < self.newest() {
            return Vec::new();
        }
        let mut changes = Vec::new();
        let known = self.accepted.iter().any(|(e, _)| *e == epoch);
        if immediate || self.held {
            for (old, _) in std::mem::take(&mut self.accepted) {
                if old != epoch {
                    changes.push(Change::Forget(old));
                }
            }
            if !known {
                changes.push(Change::Accept(epoch));
            }
            self.accepted.push((epoch, None));
            self.next = None;
            if self.held || self.send != epoch {
                changes.push(Change::SendWith(epoch));
            }
            self.send = epoch;
            self.held = false;
            return changes;
        }
        if known {
            return changes;
        }
        while self.accepted.len() >= MAX_EPOCHS {
            let Some(index) = self.accepted.iter().position(|(e, _)| *e != self.send) else {
                break;
            };
            changes.push(Change::Forget(self.accepted.remove(index).0));
        }
        self.accepted.push((epoch, None));
        changes.push(Change::Accept(epoch));
        self.next = Some((epoch, now + SEND_SWITCH_DELAY));
        changes
    }
    pub(crate) fn poll(&mut self, now: Instant) -> Vec<Change> {
        let mut changes = Vec::new();
        if let Some((epoch, at)) = self.next {
            if now >= at {
                self.next = None;
                self.send = epoch;
                changes.push(Change::SendWith(epoch));
                for (old, retire) in &mut self.accepted {
                    if *old != epoch && retire.is_none() {
                        *retire = Some(now + RETIRE_DELAY);
                    }
                }
            }
        }
        let send = self.send;
        self.accepted.retain(|(epoch, retire)| {
            let expired = *epoch != send && retire.is_some_and(|at| now >= at);
            if expired {
                changes.push(Change::Forget(*epoch));
            }
            !expired
        });
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_slots_skip_the_empty_slot_and_differ_for_neighbouring_epochs() {
        for start in [0_u64, 1, 14, 15, 16, 1000, u64::MAX - 20] {
            let slots: Vec<i32> = (start..start + 15).map(video_slot).collect();
            assert!(slots
                .iter()
                .all(|slot| (1..VIDEO_KEY_SLOTS).contains(slot) && *slot != EMPTY_VIDEO_SLOT));
            let mut unique = slots.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), slots.len());
        }
        assert!(MAX_EPOCHS < VIDEO_KEY_SLOTS as usize - 1);
    }

    #[test]
    fn a_join_overlaps_then_moves_sending_and_forgets_the_old_epoch() {
        let start = Instant::now();
        let mut schedule = KeySchedule::new(7);
        assert_eq!(schedule.rotate(8, false, start), vec![Change::Accept(8)]);
        // Both epochs are accepted, sending has not moved yet.
        assert!(schedule.accepts(7) && schedule.accepts(8));
        assert_eq!(schedule.send_epoch(), Some(7));
        assert_eq!(schedule.next_deadline(), Some(start + SEND_SWITCH_DELAY));
        assert!(schedule.poll(start + SEND_SWITCH_DELAY / 2).is_empty());
        let switched = start + SEND_SWITCH_DELAY;
        assert_eq!(schedule.poll(switched), vec![Change::SendWith(8)]);
        assert_eq!(schedule.send_epoch(), Some(8));
        assert!(schedule.accepts(7), "late packets of the old epoch still play");
        assert_eq!(schedule.next_deadline(), Some(switched + RETIRE_DELAY));
        assert_eq!(
            schedule.poll(switched + RETIRE_DELAY),
            vec![Change::Forget(7)]
        );
        assert!(!schedule.accepts(7) && schedule.accepts(8));
        assert_eq!(schedule.next_deadline(), None);
    }

    #[test]
    fn two_quick_epochs_of_one_join_send_only_with_the_last() {
        let start = Instant::now();
        let mut schedule = KeySchedule::new(1);
        schedule.rotate(2, false, start);
        let second = start + Duration::from_millis(600);
        assert_eq!(schedule.rotate(3, false, second), vec![Change::Accept(3)]);
        // The first deadline passed without a switch to epoch 2.
        assert!(schedule.poll(start + SEND_SWITCH_DELAY).is_empty());
        assert_eq!(schedule.send_epoch(), Some(1));
        assert_eq!(
            schedule.poll(second + SEND_SWITCH_DELAY),
            vec![Change::SendWith(3)]
        );
        assert!(schedule.accepts(1) && schedule.accepts(2) && schedule.accepts(3));
        let mut forgotten = schedule.poll(second + SEND_SWITCH_DELAY + RETIRE_DELAY);
        forgotten.sort_by_key(|change| match change {
            Change::Forget(epoch) => *epoch,
            _ => 0,
        });
        assert_eq!(forgotten, vec![Change::Forget(1), Change::Forget(2)]);
    }

    #[test]
    fn a_leave_holds_both_directions_and_drops_old_epochs_at_once() {
        let start = Instant::now();
        let mut schedule = KeySchedule::new(4);
        assert_eq!(schedule.hold(), vec![Change::StopSending]);
        assert!(schedule.hold().is_empty(), "a second hold changes nothing");
        assert_eq!(schedule.send_epoch(), None);
        assert!(!schedule.accepts(4));
        assert_eq!(
            schedule.rotate(5, true, start),
            vec![Change::Forget(4), Change::Accept(5), Change::SendWith(5)]
        );
        assert!(!schedule.held());
        assert_eq!(schedule.send_epoch(), Some(5));
        assert!(!schedule.accepts(4) && schedule.accepts(5));
        assert_eq!(schedule.next_deadline(), None);
    }

    #[test]
    fn a_leave_without_a_hold_still_switches_at_once() {
        let mut schedule = KeySchedule::new(4);
        assert_eq!(
            schedule.rotate(5, true, Instant::now()),
            vec![Change::Forget(4), Change::Accept(5), Change::SendWith(5)]
        );
    }

    #[test]
    fn a_leave_during_a_join_overlap_drops_every_older_epoch() {
        let start = Instant::now();
        let mut schedule = KeySchedule::new(1);
        schedule.rotate(2, false, start);
        assert_eq!(
            schedule.rotate(3, true, start),
            vec![
                Change::Forget(1),
                Change::Forget(2),
                Change::Accept(3),
                Change::SendWith(3)
            ]
        );
        // The cancelled switch to epoch 2 never happens.
        assert!(schedule.poll(start + SEND_SWITCH_DELAY * 2).is_empty());
        assert_eq!(schedule.send_epoch(), Some(3));
    }

    #[test]
    fn a_hold_that_ends_with_the_same_keys_resumes_them() {
        let mut schedule = KeySchedule::new(9);
        schedule.hold();
        assert_eq!(
            schedule.rotate(9, true, Instant::now()),
            vec![Change::SendWith(9)]
        );
        assert!(schedule.accepts(9));
    }

    #[test]
    fn a_held_call_treats_any_new_keys_as_immediate() {
        let mut schedule = KeySchedule::new(9);
        schedule.hold();
        assert_eq!(
            schedule.rotate(10, false, Instant::now()),
            vec![Change::Forget(9), Change::Accept(10), Change::SendWith(10)]
        );
    }

    #[test]
    fn older_or_repeated_epochs_change_nothing() {
        let now = Instant::now();
        let mut schedule = KeySchedule::new(6);
        assert!(schedule.rotate(5, false, now).is_empty());
        assert!(schedule.rotate(5, true, now).is_empty());
        assert!(schedule.rotate(6, false, now).is_empty());
        assert!(schedule.rotate(6, true, now).is_empty());
        schedule.rotate(7, false, now);
        assert!(schedule.rotate(7, false, now).is_empty());
        assert!(schedule.rotate(6, true, now).is_empty());
        assert_eq!(schedule.send_epoch(), Some(6));
    }

    #[test]
    fn many_joins_in_a_row_keep_a_bounded_number_of_epochs() {
        let now = Instant::now();
        let mut schedule = KeySchedule::new(1);
        let mut forgotten = Vec::new();
        for epoch in 2..=8 {
            for change in schedule.rotate(epoch, false, now) {
                if let Change::Forget(old) = change {
                    forgotten.push(old);
                }
            }
        }
        // The sending epoch is never the one dropped to make room.
        assert!(schedule.accepts(1));
        assert_eq!(forgotten, vec![2, 3, 4, 5]);
        assert!(schedule.accepts(8) && schedule.accepts(7) && schedule.accepts(6));
    }
}
