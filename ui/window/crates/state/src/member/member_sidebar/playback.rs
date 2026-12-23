// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GUILD_MEMBER_LIST_UPDATE` with the ordered protocol: each frame builds on the one before it, and its
//! steps are shown one after the other, so that people are seen to come, go and move.

use super::lists::MemberListRowsWrite;
use super::ordered::{
    apply_ordered_frame, apply_ordered_step, build_ordered_sync_ops, derive_step_groups, OrderedEntry, OrderedStep, OrderedWindow,
};
use super::range_utils::MemberListRange;
use super::updates::{MemberListUpdateDemand, MemberListUpdateTarget};
use super::{member_sidebar, ListKey, MemberSidebarStore, LOGGER};
use crate::member::guild_members::later::after;
use base::Id;
use host::gateway::connection::connection;
use host::gateway::event::{MemberListGroup, MemberListUpdate};
use host::session::session;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use view::Timer;

const ORDERED_RESYNC_BASE_MS: i32 = 1000;
const ORDERED_RESYNC_MAX_MS: i32 = 30000;
const ORDERED_FRAME_GAP_INITIAL_MS: f64 = 1000.0;
const ORDERED_FRAME_GAP_SAMPLE_MAX_MS: f64 = 2000.0;
const ORDERED_FRAME_GAP_WEIGHT: f64 = 0.25;
const ORDERED_PLAYBACK_SHARE: f64 = 0.75;
const ORDERED_PLAYBACK_MAX_MS: f64 = 1000.0;
const ORDERED_STEP_MIN_MS: f64 = 50.0;
const ORDERED_STEP_MAX_MS: f64 = 300.0;
const ORDERED_SCROLL_QUIET_MS: f64 = 150.0;

#[derive(Clone, Copy)]
pub(super) struct Motion {
    animate: bool,
    anchor: bool,
}
const MOVING: Motion = Motion { animate: true, anchor: true };
const STILL: Motion = Motion { animate: false, anchor: false };

/// The steps of a frame that are still to be shown.
struct OrderedPlayback {
    demand: MemberListUpdateDemand,
    target: MemberListUpdateTarget,
    entries: Vec<OrderedEntry>,
    groups: Vec<MemberListGroup>,
    steps: VecDeque<OrderedStep>,
    last: Rc<OrderedWindow>,
    interval_ms: f64,
    timer: Option<Timer>,
}

pub(super) struct OrderedListTracker {
    window: Option<Rc<OrderedWindow>>,
    /// A frame did not fit; the whole list has to come again.
    stale: bool,
    awaiting_full: bool,
    resync_attempts: u32,
    is_resync_due: bool,
    resync_timer: Option<Timer>,
    last_frame_at: Option<f64>,
    frame_gap_ms: f64,
    playback: Option<OrderedPlayback>,
}
pub(super) type Tracker = Rc<RefCell<OrderedListTracker>>;

impl OrderedListTracker {
    fn new() -> Self {
        Self {
            window: None,
            stale: false,
            awaiting_full: false,
            resync_attempts: 0,
            is_resync_due: false,
            resync_timer: None,
            last_frame_at: None,
            frame_gap_ms: ORDERED_FRAME_GAP_INITIAL_MS,
            playback: None,
        }
    }

    fn record_frame_gap(&mut self, now: f64) {
        if let Some(last) = self.last_frame_at.replace(now) {
            let sample = (now - last).clamp(0.0, ORDERED_FRAME_GAP_SAMPLE_MAX_MS);
            self.frame_gap_ms += (sample - self.frame_gap_ms) * ORDERED_FRAME_GAP_WEIGHT;
        }
    }

    fn cancel_resync(&mut self) {
        self.is_resync_due = false;
        self.resync_timer = None;
    }
}

/// A list on the screen.
#[derive(Default)]
pub(super) struct MemberListView {
    mounts: Cell<u32>,
    scrolled_at: Cell<f64>,
}

fn is_still_window() -> bool {
    if cfg!(target_arch = "wasm32") {
        web_sys::window().and_then(|window| window.document()).is_none_or(|document| document.hidden())
            || rx::untracked(|| ui::accessibility::accessibility().use_reduced_motion())
    } else {
        true
    }
}

impl MemberSidebarStore {
    pub(super) fn handle_ordered_list_update(&self, target: MemberListUpdateTarget, frame: &MemberListUpdate) {
        if self.is_member_list_updates_disabled(target.guild_id) {
            return;
        }
        if let Some(demand) = self.get_member_list_update_demand(&target) {
            rx::batch(|| self.take_ordered_frame(demand, target, frame));
        }
    }

    fn take_ordered_frame(&self, demand: MemberListUpdateDemand, target: MemberListUpdateTarget, frame: &MemberListUpdate) {
        let storage_key = self.resolve_storage_key(target.guild_id, demand.active.channel_id);
        let key = (target.guild_id, storage_key);
        let tracker =
            self.ordered_lists.borrow_mut().entry(key.clone()).or_insert_with(|| Rc::new(RefCell::new(OrderedListTracker::new()))).clone();
        tracker.borrow_mut().record_frame_gap(base::time::now());
        self.finish_ordered_playback(&tracker, MOVING);
        if tracker.borrow().awaiting_full && frame.base.value().is_some() {
            return;
        }
        let previous = {
            let tracker = tracker.borrow();
            if tracker.stale { None } else { tracker.window.clone() }
        };
        let result = match apply_ordered_frame(previous.as_deref(), frame, session().user_id()) {
            Ok(result) => result,
            Err(reason) => {
                LOGGER.warn(format!(
                    "Ordered member list frame of {}, {} rejected ({reason:?}), requesting a resync",
                    target.guild_id, target.list_id
                ));
                {
                    let mut tracker = tracker.borrow_mut();
                    tracker.window = None;
                    tracker.stale = true;
                    tracker.awaiting_full = false;
                }
                self.schedule_ordered_resync(&key, demand);
                return;
            }
        };
        let last = Rc::new(result.window);
        let frame_gap_ms = {
            let mut tracker = tracker.borrow_mut();
            tracker.window = Some(last.clone());
            tracker.stale = false;
            tracker.awaiting_full = false;
            tracker.cancel_resync();
            if result.diff {
                tracker.resync_attempts = 0;
            }
            tracker.frame_gap_ms
        };
        self.pending_list_updates.borrow_mut().remove(&key);
        let has_rows = self.list(key.0, &key.1).is_some_and(|list| list.has_received_initial_payload);
        let previous = previous.filter(|_| {
            result.diff && !result.steps.is_empty() && has_rows && !self.should_apply_ordered_steps_at_once(&key)
        });
        let Some(previous) = previous else {
            let motion = Motion { animate: false, anchor: result.diff };
            self.publish_ordered_rows(&demand, &target, &last.ranges, &last.entries, &last.groups, motion);
            return;
        };
        let first_steps = result.last_step_for_user.map_or(1, |step| step + 1);
        let budget_ms = (ORDERED_PLAYBACK_SHARE * frame_gap_ms).min(ORDERED_PLAYBACK_MAX_MS);
        let remaining = result.steps.len().saturating_sub(first_steps).max(1);
        tracker.borrow_mut().playback = Some(OrderedPlayback {
            demand,
            target,
            entries: previous.entries.clone(),
            groups: previous.groups.clone(),
            steps: result.steps,
            last,
            interval_ms: (budget_ms / remaining as f64).clamp(ORDERED_STEP_MIN_MS, ORDERED_STEP_MAX_MS),
            timer: None,
        });
        self.play_ordered_steps(&tracker, first_steps);
    }

    /// Call the answer when the list leaves the screen.
    pub fn attach_member_list_view(&self, guild_id: Id, channel_id: Id) -> impl FnOnce() + 'static {
        let key = (guild_id, self.resolve_storage_key(guild_id, channel_id));
        let view = self.member_list_views.borrow_mut().entry(key.clone()).or_default().clone();
        view.mounts.set(view.mounts.get() + 1);
        move || {
            view.mounts.set(view.mounts.get().saturating_sub(1));
            let mut views = member_sidebar().member_list_views.borrow_mut();
            if view.mounts.get() == 0 && views.get(&key).is_some_and(|known| Rc::ptr_eq(known, &view)) {
                views.remove(&key);
            }
        }
    }

    pub fn note_member_list_scroll(&self, guild_id: Id, channel_id: Id) {
        let key = (guild_id, rx::untracked(|| self.resolve_storage_key(guild_id, channel_id)));
        if let Some(view) = self.member_list_views.borrow().get(&key) {
            view.scrolled_at.set(base::time::now());
        }
    }

    fn should_apply_ordered_steps_at_once(&self, key: &ListKey) -> bool {
        is_still_window()
            || self
                .member_list_views
                .borrow()
                .get(key)
                .is_none_or(|view| base::time::now() - view.scrolled_at.get() < ORDERED_SCROLL_QUIET_MS)
    }

    fn play_ordered_steps(&self, tracker: &Tracker, count: usize) {
        let Some(mut playback) = tracker.borrow_mut().playback.take() else { return };
        playback.timer = None;
        let last = playback.last.clone();
        let mut played = 0;
        while let Some(step) = playback.steps.pop_front() {
            apply_ordered_step(&mut playback.entries, &step, &last.ranges);
            played += 1;
            if playback.steps.is_empty() {
                tracker.borrow_mut().playback = Some(playback);
                self.finish_ordered_playback(tracker, MOVING);
                return;
            }
            if played < count {
                continue;
            }
            let Some(groups) = derive_step_groups(&playback.groups, &last.groups, &playback.entries, &last.ranges) else {
                continue;
            };
            playback.groups = groups;
            let OrderedPlayback { demand, target, entries, groups, .. } = &playback;
            if !self.publish_ordered_rows(demand, target, &last.ranges, entries, groups, MOVING) {
                return;
            }
            let (guild_id, channel_id) = (target.guild_id, demand.active.channel_id);
            let waiting = tracker.clone();
            playback.timer = after(playback.interval_ms as i32, move || {
                let store = member_sidebar();
                let key = (guild_id, store.resolve_storage_key(guild_id, channel_id));
                if store.should_apply_ordered_steps_at_once(&key) {
                    store.finish_ordered_playback(&waiting, Motion { animate: false, anchor: true });
                } else {
                    store.play_ordered_steps(&waiting, 1);
                }
            });
            tracker.borrow_mut().playback = Some(playback);
            return;
        }
    }

    fn finish_ordered_playback(&self, tracker: &Tracker, motion: Motion) {
        let Some(playback) = tracker.borrow_mut().playback.take() else { return };
        let last = &playback.last;
        self.publish_ordered_rows(&playback.demand, &playback.target, &last.ranges, &last.entries, &last.groups, motion);
    }

    fn publish_ordered_rows(
        &self,
        demand: &MemberListUpdateDemand,
        target: &MemberListUpdateTarget,
        ranges: &[MemberListRange],
        entries: &[OrderedEntry],
        groups: &[MemberListGroup],
        motion: Motion,
    ) -> bool {
        if !self.is_member_list_update_accepted(demand, target) || self.is_member_list_updates_disabled(target.guild_id) {
            return false;
        }
        rx::batch(|| {
            let key = (target.guild_id, self.resolve_storage_key(target.guild_id, demand.active.channel_id));
            self.seeded_list_keys.borrow_mut().remove(&key);
            self.register_wire_list_channel(target);
            self.write_list_rows(
                target.guild_id,
                &key.1,
                &MemberListRowsWrite {
                    member_count: target.member_count,
                    online_count: target.online_count,
                    groups,
                    ops: &build_ordered_sync_ops(ranges, entries, groups),
                    is_whole: true,
                    animate: motion.animate,
                    anchor: motion.anchor,
                },
            );
        });
        true
    }

    fn schedule_ordered_resync(&self, key: &ListKey, demand: MemberListUpdateDemand) {
        let Some(tracker) = self.ordered_lists.borrow().get(key).cloned() else { return };
        if tracker.borrow().is_resync_due {
            return;
        }
        let delay = match tracker.borrow().resync_attempts {
            0 => 0,
            attempts => ORDERED_RESYNC_BASE_MS.saturating_mul(1 << (attempts - 1).min(20)).min(ORDERED_RESYNC_MAX_MS),
        };
        let due = key.clone();
        let timer = after(delay, move || member_sidebar().send_ordered_resync(&due, demand));
        let mut tracker = tracker.borrow_mut();
        tracker.is_resync_due = timer.is_some();
        tracker.resync_timer = timer;
    }

    fn send_ordered_resync(&self, key: &ListKey, demand: MemberListUpdateDemand) {
        let Some(tracker) = self.ordered_lists.borrow().get(key).cloned() else { return };
        {
            let mut tracker = tracker.borrow_mut();
            tracker.cancel_resync();
            if !tracker.stale || tracker.awaiting_full {
                return;
            }
        }
        if !self.is_member_list_update_demand_current(&demand) {
            return;
        }
        tracker.borrow_mut().resync_attempts += 1;
        let sent = self.sent.borrow().clone();
        if let Some(sent) = sent {
            let is_same = sent.guild_id == demand.active.guild_id && sent.channel_id == demand.active.channel_id;
            if is_same && connection().connected.get_untracked() {
                sent.send(false);
            }
        }
        self.schedule_ordered_resync(key, demand);
    }

    pub(super) fn cancel_ordered_resync(&self, key: &ListKey) {
        if let Some(tracker) = self.ordered_lists.borrow().get(key) {
            tracker.borrow_mut().cancel_resync();
        }
    }

    /// `settle`: what is being shown step by step is shown to its end first.
    pub(super) fn clear_ordered_list(&self, key: &ListKey, settle: bool) {
        let Some(tracker) = self.ordered_lists.borrow().get(key).cloned() else { return };
        if settle {
            self.finish_ordered_playback(&tracker, STILL);
        }
        {
            let mut tracker = tracker.borrow_mut();
            tracker.playback = None;
            tracker.cancel_resync();
        }
        self.ordered_lists.borrow_mut().remove(key);
    }

    pub(super) fn clear_ordered_lists(&self, guild_id: Option<Id>) {
        let keys: Vec<ListKey> =
            self.ordered_lists.borrow().keys().filter(|(guild, _)| guild_id.is_none_or(|id| id == *guild)).cloned().collect();
        for key in keys {
            self.clear_ordered_list(&key, false);
        }
    }

    pub fn handle_gateway_disconnected(&self) {
        let trackers: Vec<Tracker> = self.ordered_lists.borrow().values().cloned().collect();
        rx::batch(|| {
            for tracker in trackers {
                self.finish_ordered_playback(&tracker, STILL);
                let mut tracker = tracker.borrow_mut();
                tracker.cancel_resync();
                tracker.window = None;
                tracker.stale = false;
                tracker.awaiting_full = true;
                tracker.resync_attempts = 0;
            }
        });
        self.list_subscribed_channel_ids.borrow_mut().clear();
        self.synced_member_list_guild_ids.borrow_mut().clear();
        self.sent.take();
    }
}
