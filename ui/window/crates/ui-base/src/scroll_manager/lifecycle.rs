// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/ScrollManager.ts (lifecycle..., propsApplyUpdate, useScrollManager)

use super::{
    resolve_jump_pre_snap, resolve_jump_pre_snap_origin, resolve_jump_target_id, Data, Initial, JumpType, MessageWindow,
    ScrollManager, ScrollManagerProps, ScrollPinResult,
};
use crate::accessibility::accessibility;
use crate::scroller::{use_scroller, ScrollerHandle};
use crate::state::dimension;
use crate::utils::{later, Debounced};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;

const LOAD_PAUSE_MIN_GROWTH_PX: f64 = 100.0;

fn new_data(scroller: ScrollerHandle, props: ScrollManagerProps, persist: Callback) -> Data {
    let channel_id = props.channel.id;
    let (pinned, remembered) = rx::untracked(|| {
        if props.messages.jump().destination_id.is_some() {
            return (false, None);
        }
        let pinned = dimension().channel_pinned_to_end(channel_id);
        (pinned, dimension().channel(channel_id).filter(|_| !pinned).map(|at| at.scroll_top))
    });
    Data {
        scroller,
        load_is_active: Cell::new(props.messages.loading_more()),
        props: RefCell::new(Rc::new(props)),
        anchor_automatic: Cell::default(),
        anchor_fetch: Cell::default(),
        anchor_fetch_fallback: Cell::default(),
        anchor_focus: Cell::default(),
        jump_is_active: Cell::new(false),
        pin_is_at_bottom: Cell::new(pinned),
        pin_is_currently_at_bottom: Cell::new(false),
        pin_is_scrolling_programmatically: Cell::new(false),
        is_disposed: Cell::new(false),
        edit_is_active: Cell::new(false),
        anchor_timer: RefCell::default(),
        anchor_deadline: Cell::new(0.0),
        deferred_older_timer: RefCell::default(),
        resize_reentry_guard: Cell::new(false),
        resize_container_height: Cell::new(-1.0),
        initial: Cell::new(Initial::Pending(remembered)),
        cache_offset_height: Cell::new(0.0),
        cache_scroll_height: Cell::new(0.0),
        cache_scroll_top: Cell::new(-1.0),
        cache_previous_scroll_top: Cell::new(None),
        load_prepend_snapshot: Cell::new(None),
        load_last_direction: Cell::new(None),
        load_scroll_height_before: Cell::new(0.0),
        load_paused_until_user_scroll: Cell::new(false),
        pin_pre_update_state: Cell::new(None),
        cached_view_anchor: Cell::new(None),
        jump_ticket: Cell::new(None),
        jump_token: Cell::new(0),
        persist_debounced: Debounced::new(200, move |()| persist.run()),
    }
}

impl ScrollManager {
    /// Called while rendering: the page still shows the messages of last time.
    fn before_update(self, focus_anchor_id: Option<base::Id>, next: &dyn MessageWindow) {
        let data = self.data();
        data.cached_view_anchor.set(None);
        let props = self.props();
        let known = &*props.messages;
        // Stored messages give way to newer ones: stay with what is being read.
        if self.is_initialized()
            && self.pin_is_at_bottom()
            && !self.jump_is_active()
            && known.channel_id() == next.channel_id()
            && known.cached()
            && !next.cached()
            && next.jump().destination_id.is_none()
            && !known.last_is_sending()
            && !next.last_is_sending()
            && known.last_id() != next.last_id()
        {
            data.cached_view_anchor.set(self.find_top_visible());
        }
        if !self.has_any_anchor() && focus_anchor_id.is_none() {
            let pinned = self.pin_is_at_bottom()
                || data.pin_is_currently_at_bottom.get()
                || data.pin_is_scrolling_programmatically.get();
            let at_end = ScrollPinResult { distance_from_bottom: 0.0, is_at_bottom: true, is_pinned: true };
            return data.pin_pre_update_state.set(pinned.then_some(at_end));
        }
        self.update_anchors(focus_anchor_id);
    }

    /// The page shows the new messages, and is not drawn yet.
    fn after_update(self, next: ScrollManagerProps) {
        let data = self.data();
        if data.is_disposed.get() {
            return;
        }
        let next = Rc::new(next);
        let before = data.props.replace(next.clone());
        let was_pinned = data.pin_pre_update_state.take().is_some_and(|state| state.is_pinned);
        let (previous, messages) = (&*before.messages, &*next.messages);
        let state = self.metrics();
        let height_changed = self.is_height_change(state);
        let cached_view_anchor = data.cached_view_anchor.take().filter(|_| height_changed);
        if let Some(anchor) = cached_view_anchor {
            data.pin_is_at_bottom.set(false);
            data.pin_is_currently_at_bottom.set(false);
            self.set_anchor_automatic(Some(anchor));
            next.on_pinned_to_bottom.call(false);
        }
        data.cache_offset_height.set(state.offset_height);
        data.cache_scroll_height.set(state.scroll_height);
        data.load_is_active.set(messages.loading_more());
        if previous.channel_id() != messages.channel_id() {
            data.load_paused_until_user_scroll.set(false);
        } else if previous.loading_more() && !messages.loading_more() {
            let growth = (state.scroll_height - data.load_scroll_height_before.get()).abs();
            data.load_paused_until_user_scroll.set(growth < LOAD_PAUSE_MIN_GROWTH_PX);
        }
        if !self.is_initialized() {
            return if self.is_ready() { self.restore_initial() } else { self.apply_placeholder_position() };
        }
        let jump = messages.jump();
        let same_ticket = jump.ticket == previous.jump().ticket;
        if jump.destination_id.is_some() {
            if self.load_is_in_progress() {
                return;
            }
            let Some(target) = resolve_jump_target_id(messages) else {
                next.handle_jump_highlight.call((None, jump.ticket));
                return self.jump_stop(false);
            };
            if data.jump_ticket.get() == Some(jump.ticket) || (same_ticket && self.jump_is_active()) {
                return;
            }
            let animate = data.resize_container_height.get() > 0.0 && jump.kind == JumpType::Animated;
            let from = resolve_jump_pre_snap_origin(previous, messages);
            let reduced_motion = !rx::untracked(|| accessibility().use_smooth_scrolling());
            let pre_snap = resolve_jump_pre_snap(target, from, animate, self.jump_is_active(), reduced_motion);
            return self.align_to_message(target, animate, pre_snap);
        }
        if jump.landed_at_live_edge && !same_ticket {
            next.handle_jump_highlight.call((None, jump.ticket));
            self.jump_begin(Some(jump.ticket));
            return self.scroll_set_to_bottom(false);
        }
        if messages.last_is_sending() && previous.last_id() != messages.last_id() {
            let follows = rx::untracked(|| accessibility().scroll_to_bottom_on_message_send());
            if self.pin_is_at_bottom() || (follows && !messages.has_more_after()) {
                self.scroll_set_to_bottom(false);
            }
            return;
        }
        if before.focus_anchor_id != next.focus_anchor_id {
            if let Some(element) = next.focus_anchor_id.and_then(|id| self.message_element(id)) {
                return self.reveal(&element);
            }
        }
        if height_changed {
            self.fix_position(state, cached_view_anchor.is_none() && was_pinned);
        }
    }

    fn cleanup(self) {
        let data = self.data();
        data.is_disposed.set(true);
        data.persist_debounced.cancel();
        later(data.anchor_timer.take());
        later(data.deferred_older_timer.take());
        data.jump_token.set(data.jump_token.get().wrapping_add(1));
    }
}

/// One manager for the life of the component; give the component the channel's id as its `key`.
pub fn use_scroll_manager(props: ScrollManagerProps) -> ScrollManager {
    let scroller = use_scroller();
    let itself = use_ref(|| None::<ScrollManager>);
    let persist = move |()| {
        if let Some(manager) = itself.get() {
            manager.persist();
        }
    };
    let manager = ScrollManager(use_ref(|| Rc::new(new_data(scroller, props.clone(), Callback::new(persist)))));
    itself.set(Some(manager));
    manager.before_update(props.focus_anchor_id, &*props.messages);
    use_layout_effect(Always, move || manager.after_update(props));
    use_layout_effect((), move || move || manager.cleanup());
    manager
}
