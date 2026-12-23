// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/hooks/useMemberListSubscription.ts

use base::constants::gateway_constants::MEMBER_LIST_RANGE_MAX_SPAN;
use base::Id;
use host::gateway::connection;
use host::log::Logger;
use state::member::member_sidebar::range_utils::{
    are_normalized_member_list_ranges_equal, normalize_member_list_ranges, NormalizedMemberListRanges,
};
use state::member_sidebar;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui_base::utils::later;
use view::prelude::*;

const MEMBER_LIST_SUBSCRIPTION_SETTLE_MS: i32 = 50;
const MEMBER_LIST_RESUBSCRIBE_DELAY_MS: i32 = 1000;
const MEMBER_LIST_MAX_RESUBSCRIBE_ATTEMPTS: u32 = 3;
static LOGGER: Logger = Logger::new("useMemberListSubscription");

pub fn initial_member_list_subscription_ranges() -> NormalizedMemberListRanges {
    normalize_member_list_ranges(&[(0, MEMBER_LIST_RANGE_MAX_SPAN)])
}

fn create_member_list_subscription_owner_id() -> Str {
    thread_local!(static NEXT: Cell<u64> = const { Cell::new(0) });
    NEXT.set(NEXT.get() + 1);
    format!("member-list-subscription:{}", NEXT.get()).into()
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Offline,
    Hydrating,
    Settled,
}

/// Asks the server for a list, again where it does not answer, and lives as long as the list is shown.
struct Control {
    guild_id: Id,
    channel_id: Id,
    owner_id: Str,
    desired_ranges: Rc<RefCell<NormalizedMemberListRanges>>,
    disposed: Cell<bool>,
    reconciliation_scheduled: Cell<bool>,
    retry_timer: RefCell<Option<Timer>>,
    resubscribe_attempt_count: Cell<u32>,
    phase: Cell<Phase>,
}

fn is_gateway_live() -> bool {
    connection().ready.get() && connection().connected.get()
}

impl Control {
    fn clear_retry_timer(&self) {
        let timer = self.retry_timer.take();
        later(timer);
    }

    fn gateway_available(&self) -> bool {
        is_gateway_live() && connection().session_id.with(Option::is_some)
    }

    fn owns_subscription(&self) -> bool {
        member_sidebar().is_active_member_list_subscription_owner(self.guild_id, self.channel_id, Some(&self.owner_id))
    }

    fn claim(&self) {
        member_sidebar().claim_member_list_subscription(self.guild_id, self.channel_id, Some(&self.owner_id));
    }

    fn ranges(&self) -> NormalizedMemberListRanges {
        self.desired_ranges.borrow().clone()
    }

    fn resend_stale_subscription(self: &Rc<Self>) {
        self.clear_retry_timer();
        if self.disposed.get() || !self.owns_subscription() {
            return;
        }
        if !self.gateway_available() {
            self.phase.set(Phase::Offline);
            return;
        }
        let attempt = self.resubscribe_attempt_count.get() + 1;
        self.resubscribe_attempt_count.set(attempt);
        let (guild, channel) = (self.guild_id, self.channel_id);
        LOGGER.debug(format!("Member list hydration stalled; resending the subscription of {channel} in {guild}, attempt {attempt}"));
        self.send_desired_request(true);
    }

    fn schedule_resubscribe(self: &Rc<Self>) {
        if self.retry_timer.borrow().is_some()
            || self.resubscribe_attempt_count.get() >= MEMBER_LIST_MAX_RESUBSCRIBE_ATTEMPTS
        {
            return;
        }
        let control = Rc::downgrade(self);
        self.retry_timer.replace(Some(Timer::after(MEMBER_LIST_RESUBSCRIBE_DELAY_MS, move || {
            if let Some(control) = control.upgrade() {
                control.resend_stale_subscription();
            }
        })));
    }

    fn verify_hydration(self: &Rc<Self>) {
        if self.disposed.get() || !self.owns_subscription() {
            return;
        }
        if member_sidebar().has_hydrated_ranges(self.guild_id, self.channel_id, &self.ranges()) {
            self.clear_retry_timer();
            self.resubscribe_attempt_count.set(0);
            self.phase.set(Phase::Settled);
        } else if self.phase.get() != Phase::Offline {
            self.phase.set(Phase::Hydrating);
            self.schedule_resubscribe();
        }
    }

    fn send_desired_request(self: &Rc<Self>, force_resend: bool) {
        self.clear_retry_timer();
        if self.disposed.get() || !self.gateway_available() {
            self.phase.set(Phase::Offline);
            return;
        }
        if !self.owns_subscription() {
            self.claim();
        }
        let ranges = self.ranges();
        let (guild, channel) = (self.guild_id, self.channel_id);
        let reached_wire =
            member_sidebar().retry_channel_subscription(guild, channel, &ranges, &self.owner_id, force_resend);
        if !reached_wire && !self.owns_subscription() {
            self.phase.set(Phase::Offline);
            return;
        }
        self.phase.set(Phase::Hydrating);
        self.verify_hydration();
    }

    fn handle_desired_ranges(self: &Rc<Self>, changed: bool) {
        if self.disposed.get() {
            return;
        }
        let was_owner = self.owns_subscription();
        if !was_owner {
            self.claim();
        }
        let is_news = changed || (!was_owner && self.owns_subscription());
        if is_news {
            self.clear_retry_timer();
            self.resubscribe_attempt_count.set(0);
        }
        if !self.gateway_available() {
            self.phase.set(Phase::Offline);
            return;
        }
        if !self.owns_subscription() {
            return;
        }
        let (guild, channel) = (self.guild_id, self.channel_id);
        member_sidebar().update_channel_subscription_ranges_locally(guild, channel, &self.ranges(), &self.owner_id);
        if is_news {
            self.send_desired_request(false);
        }
    }

    fn reconcile_subscription(self: &Rc<Self>) {
        if self.disposed.get() || !self.gateway_available() {
            return;
        }
        if !self.owns_subscription() {
            if member_sidebar().has_active_member_list_subscription() {
                return;
            }
            self.claim();
        }
        self.send_desired_request(false);
    }

    fn schedule_reconciliation(self: &Rc<Self>) {
        if self.disposed.get() || self.reconciliation_scheduled.replace(true) {
            return;
        }
        let control = self.clone();
        view::queue_microtask(move || {
            control.reconciliation_scheduled.set(false);
            control.reconcile_subscription();
        });
    }

    /// Until the answer is dropped.
    fn listen(self: &Rc<Self>) -> Vec<rx::Disposer> {
        let (guild, channel) = (self.guild_id, self.channel_id);
        let again = || {
            let control = self.clone();
            move || control.schedule_reconciliation()
        };
        let (session, generation, no_list, live) = (again(), again(), again(), again());
        let (lost, hydrated) = (self.clone(), self.clone());
        let ranges = self.desired_ranges.clone();
        let hydration = move || {
            let ranges = ranges.borrow().clone();
            member_sidebar().has_hydrated_ranges(guild, channel, &ranges)
        };
        let listeners = vec![
            rx::reaction(|| member_sidebar().session_version(), move |_, _| session()),
            rx::reaction(|| member_sidebar().member_list_subscription_generation(), move |_, _| generation()),
            rx::reaction(is_gateway_live, move |is_available, _| {
                if is_available {
                    return live();
                }
                lost.clear_retry_timer();
                member_sidebar().handle_gateway_disconnected();
                lost.phase.set(Phase::Offline);
            }),
            rx::reaction(
                move || member_sidebar().get_list(guild, channel).is_some(),
                move |has_list, _| {
                    if !has_list {
                        no_list();
                    }
                },
            ),
            rx::reaction(hydration, move |_, _| hydrated.verify_hydration()),
        ];
        rx::untracked(|| self.verify_hydration());
        listeners
    }
}

/// The answer changes the rows that are asked for, a moment after the scrolling rests.
pub fn use_member_list_subscription(guild_id: Id, channel_id: Id, enabled: bool) -> Callback<NormalizedMemberListRanges> {
    let owner_id = use_memo((), create_member_list_subscription_owner_id);
    let channel_id = use_shared_list_channel_id(guild_id, channel_id);
    let desired_ranges = use_memo((), || Rc::new(RefCell::new(initial_member_list_subscription_ranges())));
    let settle_timer = use_ref(|| None::<Timer>);
    let control_ref = use_ref(|| None::<Rc<Control>>);
    let clear_settle_timer = move || later(settle_timer.take());

    let send_without_control = with!((owner_id) move |ranges: &NormalizedMemberListRanges| {
        if !member_sidebar().is_active_member_list_subscription_owner(guild_id, channel_id, Some(&owner_id)) {
            member_sidebar().claim_member_list_subscription(guild_id, channel_id, Some(&owner_id));
        }
        member_sidebar().subscribe_to_channel(guild_id, channel_id, ranges, Some(&owner_id));
    });
    let send_without_control = Rc::new(send_without_control);

    let subscribe = use_callback((guild_id, channel_id, enabled), with!((desired_ranges) move |ranges: NormalizedMemberListRanges| {
        if !enabled {
            return;
        }
        let mut next = normalize_member_list_ranges(&ranges);
        if next.is_empty() {
            next = initial_member_list_subscription_ranges();
        }
        let known = desired_ranges.borrow().clone();
        clear_settle_timer();
        if are_normalized_member_list_ranges_equal(&known, &next) {
            match control_ref.get() {
                Some(control) => {
                    control.handle_desired_ranges(false);
                    control.verify_hydration();
                }
                None => send_without_control(&known),
            }
            return;
        }
        let commit = with!((desired_ranges, send_without_control) move || {
            clear_settle_timer();
            desired_ranges.replace(next.clone());
            match control_ref.get() {
                Some(control) => control.handle_desired_ranges(true),
                None => send_without_control(&next),
            }
        });
        settle_timer.set(Some(Timer::after(MEMBER_LIST_SUBSCRIPTION_SETTLE_MS, commit)));
    }));

    use_effect((guild_id, channel_id, enabled), with!((desired_ranges) move || {
        desired_ranges.replace(initial_member_list_subscription_ranges());
        clear_settle_timer();
    }));
    use_effect((), move || clear_settle_timer);
    use_effect((guild_id, channel_id, enabled), move || {
        if !enabled {
            return None;
        }
        let control = Rc::new(Control {
            guild_id,
            channel_id,
            owner_id,
            desired_ranges,
            disposed: Cell::new(false),
            reconciliation_scheduled: Cell::new(false),
            retry_timer: RefCell::new(None),
            resubscribe_attempt_count: Cell::new(0),
            phase: Cell::new(Phase::Offline),
        });
        control_ref.set(Some(control.clone()));
        let listeners = control.listen();
        control.schedule_reconciliation();
        Some(move || {
            control.disposed.set(true);
            if control_ref.with(|known| known.as_ref().is_some_and(|known| Rc::ptr_eq(known, &control))) {
                control_ref.set(None);
            }
            control.clear_retry_timer();
            drop(listeners);
            member_sidebar().release_member_list_subscription(guild_id, channel_id, &control.owner_id);
        })
    });
    subscribe
}

/// Channels that share a list keep the subscription of the first one.
fn use_shared_list_channel_id(guild_id: Id, channel_id: Id) -> Id {
    let list_key = member_sidebar().get_list_identity_key(guild_id, channel_id);
    let subscribed = use_ref(|| (guild_id, list_key.clone(), channel_id));
    subscribed.update(|known| {
        if known.0 != guild_id || known.1 != list_key {
            *known = (guild_id, list_key, channel_id);
        }
        known.2
    })
}
