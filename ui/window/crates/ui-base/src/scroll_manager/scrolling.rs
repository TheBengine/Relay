// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/ScrollManager.ts (scroll..., layout..., dimension...)

use super::{
    evaluate_scroll_pinning, resolve_container_resize_shift, ContainerResizeShift, Direction, Initial, ScrollManager,
    ScrollMetrics, ScrollPinResult, ScrollRegion, BOTTOM_LOCK_TOLERANCE,
};
use crate::hooks::swipe_velocity::now;
use crate::scroller::{Glide, Resized};
use crate::state::dimension::{dimension, ChannelDimensions};
use crate::utils::later;
use base::constants::limit_constants::MAX_MESSAGES_PER_CHANNEL;
use view::prelude::*;
use view::web::ResizeObserverEntry;

const ANCHOR_SCROLL_IDLE_MS: f64 = 35.0;

impl ScrollManager {
    pub(super) fn pin_state(self, state: ScrollMetrics) -> ScrollPinResult {
        let has_more_after = self.props().messages.has_more_after();
        evaluate_scroll_pinning(state, BOTTOM_LOCK_TOLERANCE, self.pin_is_at_bottom(), has_more_after)
    }

    pub(super) fn is_height_change(self, state: ScrollMetrics) -> bool {
        let data = self.data();
        state.offset_height != data.cache_offset_height.get() || state.scroll_height != data.cache_scroll_height.get()
    }

    fn keep_top_visible(self) {
        let data = self.data();
        if data.anchor_automatic.get().is_none() && !self.jump_is_active() {
            self.set_anchor_automatic(self.find_top_visible());
        }
    }

    /// Looks at where the column is now, tells about it, and loads what is needed. Call it after scrolling by hand.
    pub fn scroll_handle(self) {
        self.handle_scroll(None);
    }

    pub fn handle_scroll(self, event: Option<&AnyEvent>) {
        let data = self.data();
        if data.is_disposed.get() || !self.is_initialized() {
            return;
        }
        let state = self.metrics();
        let height_changed = self.is_height_change(state);
        let pinned_to_end = (height_changed && self.pin_is_at_bottom())
            || data.pin_is_scrolling_programmatically.get()
            || self.pin_state(state).is_pinned;
        if data.pin_is_currently_at_bottom.replace(pinned_to_end) != pinned_to_end {
            self.props().on_pinned_to_bottom.call(pinned_to_end);
        }
        if height_changed {
            later(data.anchor_timer.take());
            data.anchor_deadline.set(0.0);
            if !self.pin_is_at_bottom() {
                self.keep_top_visible();
            }
            data.cache_scroll_top.set(state.scroll_top);
            self.fix_position(state, pinned_to_end);
        } else {
            let of_a_child = |event: &AnyEvent| {
                event.target_element().as_ref() != self.viewport().as_ref().map(|viewport| viewport.as_ref())
            };
            if event.is_some_and(of_a_child) {
                return;
            }
            if data.cache_scroll_top.get() != state.scroll_top {
                if data.load_paused_until_user_scroll.get()
                    && event.is_some()
                    && self.trigger_region(state) != ScrollRegion::Top
                {
                    data.load_paused_until_user_scroll.set(false);
                }
                data.pin_is_at_bottom.set(pinned_to_end);
                if pinned_to_end {
                    self.set_anchor_automatic(None);
                } else if data.anchor_automatic.get().is_some() {
                    self.update_automatic_anchor(state.scroll_top, None);
                } else {
                    self.set_anchor_automatic(self.find_top_visible());
                }
                data.cache_scroll_top.set(state.scroll_top);
                self.schedule_idle_check();
            }
        }
        self.update_focus_anchor(data.anchor_focus.get().map(|focus| focus.id), state.scroll_top, state.offset_height, None);
        data.persist_debounced.call(());
        self.load_where_needed(state);
    }

    fn schedule_idle_check(self) {
        let data = self.data();
        data.anchor_deadline.set(now() + ANCHOR_SCROLL_IDLE_MS);
        if data.anchor_timer.borrow().is_none() {
            self.start_idle_timer(ANCHOR_SCROLL_IDLE_MS);
        }
    }

    fn start_idle_timer(self, ms: f64) {
        let timer = Timer::after(ms as i32, move || {
            let data = self.data();
            if data.is_disposed.get() {
                return later(data.anchor_timer.take());
            }
            let left = data.anchor_deadline.get() - now();
            if left > 0.0 {
                return self.start_idle_timer(left);
            }
            later(data.anchor_timer.take());
            data.cache_previous_scroll_top.set(None);
            if self.is_height_change(self.metrics()) {
                self.scroll_handle();
            } else if !self.pin_is_at_bottom() && data.anchor_automatic.get().is_none() {
                self.set_anchor_automatic(self.find_top_visible());
            }
        });
        later(self.data().anchor_timer.replace(Some(timer)));
    }

    /// For `onResize` of the `Scroller`.
    pub fn on_resize(self) -> Callback<(ResizeObserverEntry, Resized)> {
        Callback::new(move |(entry, which): (ResizeObserverEntry, Resized)| {
            let data = self.data();
            if data.is_disposed.get() || data.resize_reentry_guard.replace(true) {
                return;
            }
            match which {
                Resized::Container => {
                    let height = entry.content_rect().height();
                    let previous = data.resize_container_height.replace(height);
                    let delta = if previous == -1.0 { 0.0 } else { previous - height };
                    self.resized_by((delta != 0.0).then_some(delta));
                }
                Resized::Content => self.resized_by(None),
            }
            data.resize_reentry_guard.set(false);
        })
    }

    /// `layoutHandleResized()`: something may have changed its height.
    pub fn handle_resized(self) {
        self.resized_by(None);
    }

    fn resized_by(self, height_delta: Option<f64>) {
        let data = self.data();
        if data.is_disposed.get() {
            return;
        }
        let state = self.metrics();
        if !self.is_initialized() {
            if self.is_height_change(state) {
                data.cache_offset_height.set(state.offset_height);
                data.cache_scroll_height.set(state.scroll_height);
                self.apply_placeholder_position();
            }
            return;
        }
        if height_delta.is_some_and(|delta| self.apply_shift(delta)) {
            return;
        }
        let state = self.metrics();
        if !self.is_height_change(state) {
            return self.scroll_handle();
        }
        let stick = self.pin_is_at_bottom()
            || self.pin_state(state).is_pinned
            || data.pin_is_scrolling_programmatically.get();
        if !stick {
            self.keep_top_visible();
        }
        self.fix_position(state, stick);
    }

    /// The column itself became `height_delta` lower.
    fn apply_shift(self, height_delta: f64) -> bool {
        if self.viewport().is_none() {
            return false;
        }
        let edit = self.data().edit_is_active.get();
        match resolve_container_resize_shift(height_delta, self.pin_is_at_bottom(), edit, self.metrics()) {
            ContainerResizeShift::None => false,
            ContainerResizeShift::Pin => {
                self.scroll_to(f64::MAX, false, Some(self.handle()));
                true
            }
            ContainerResizeShift::Shift(to) => {
                self.scroll_merge_to(to, Some(self.handle()));
                true
            }
        }
    }

    /// The content has another height: back to the end, or to the message that was on top.
    pub(super) fn fix_position(self, state: ScrollMetrics, force_at_bottom: bool) {
        let data = self.data();
        data.cache_offset_height.set(state.offset_height);
        data.cache_scroll_height.set(state.scroll_height);
        let direction = data.load_last_direction.get().filter(|_| !self.load_is_in_progress());
        if direction == Some(Direction::Before) {
            if let Some((scroll_top, scroll_height)) = data.load_prepend_snapshot.take() {
                data.load_last_direction.set(None);
                if self.anchor_fix().is_some() {
                    return self.fix_scroll_position();
                }
                let added = state.scroll_height - scroll_height;
                if added != 0.0 {
                    let max = (state.scroll_height - self.metrics().offset_height).max(0.0);
                    data.pin_is_at_bottom.set(false);
                    return self.scroll_merge_to((scroll_top + added).min(max).max(0.0), Some(self.handle()));
                }
            }
        }
        if direction == Some(Direction::After) {
            data.load_last_direction.set(None);
            if !force_at_bottom && !self.pin_is_at_bottom() {
                return self.fix_scroll_position();
            }
        }
        if self.jump_is_active() {
            return self.fix_jump_target();
        }
        let holds = force_at_bottom || self.pin_is_at_bottom() || self.pin_state(self.metrics()).is_pinned;
        if holds && !self.props().messages.has_more_after() {
            data.pin_is_scrolling_programmatically.set(true);
            let arrived = Callback::new(move |()| {
                let data = self.data();
                data.pin_is_scrolling_programmatically.set(false);
                data.pin_is_at_bottom.set(true);
                self.scroll_handle();
            });
            return self.scroll_to(f64::MAX, false, Some(arrived));
        }
        self.fix_scroll_position();
    }

    pub fn scroll_to(self, to: f64, animate: bool, callback: Option<Callback>) {
        if self.data().is_disposed.get() {
            return;
        }
        if self.viewport().is_some() {
            self.scroller().scroll_to(to, Glide { animate, callback });
        }
        self.persist_soon();
    }

    pub(super) fn scroll_merge_to(self, to: f64, callback: Option<Callback>) {
        if self.data().is_disposed.get() {
            return;
        }
        if self.viewport().is_some() {
            self.scroller().merge_to(to, callback);
        }
        self.persist_soon();
    }

    /// To the newest message, which is loaded first when needed.
    pub fn scroll_set_to_bottom(self, animate: bool) {
        let data = self.data();
        if data.is_disposed.get() {
            return;
        }
        if !self.is_initialized() {
            return self.apply_placeholder_position();
        }
        let props = self.props();
        self.jump_stop(true);
        dimension().record_channel(props.channel.id, AT_END);
        if props.messages.has_more_after() {
            return props.stores.jump_to_live_edge(props.channel.id, MAX_MESSAGES_PER_CHANNEL);
        }
        data.pin_is_scrolling_programmatically.set(true);
        data.pin_is_at_bottom.set(true);
        let arrived = Callback::new(move |()| {
            let data = self.data();
            data.jump_is_active.set(false);
            data.jump_ticket.set(None);
            data.pin_is_scrolling_programmatically.set(false);
            self.scroll_handle();
        });
        self.scroll_to(f64::MAX, animate, Some(arrived));
    }

    pub fn page_backward(self, animate: bool) {
        if !self.data().is_disposed.get() && self.is_initialized() {
            self.scroller().page_backward(animate);
        }
    }
    pub fn page_forward(self, animate: bool) {
        if !self.data().is_disposed.get() && self.is_initialized() {
            self.scroller().page_forward(animate);
        }
    }

    fn persist_soon(self) {
        if self.pin_is_at_bottom() { self.persist() } else { self.data().persist_debounced.call(()) }
    }

    /// Positions are remembered without the placeholders above, whose height changes.
    pub(super) fn persist(self) {
        let data = self.data();
        if data.is_disposed.get() || self.jump_is_active() || data.initial.get() != Initial::Done {
            return;
        }
        let at = if self.pin_is_at_bottom() {
            AT_END
        } else {
            let state = self.metrics();
            let spacer = self.unloaded_spacer_height();
            ChannelDimensions {
                scroll_top: state.scroll_top - spacer,
                scroll_height: state.scroll_height - spacer,
                offset_height: state.offset_height,
            }
        };
        dimension().record_channel(self.props().channel.id, at);
    }
}

/// What stands for "at the end" in [`dimension`].
const AT_END: ChannelDimensions = ChannelDimensions { scroll_top: 1.0, scroll_height: 1.0, offset_height: 0.0 };
