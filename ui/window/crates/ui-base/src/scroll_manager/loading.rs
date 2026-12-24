// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/ScrollManager.ts (load..., scrollIsInPlaceholderRegion)

use super::anchors::keyboard_mode_enabled;
use super::{Direction, ScrollManager, ScrollMetrics, ScrollRegion, UNREAD_LOAD_TRIGGER_LIFT};
use crate::theme::rem_from_px::rem_scale;
use crate::utils::later;
use base::constants::limit_constants::MAX_MESSAGES_PER_CHANNEL;
use view::prelude::*;

const DEFERRED_OLDER_SCROLL_SETTLE_MS: i32 = 120;
const DEFERRED_OLDER_SLICE_MESSAGES: usize = 16;

impl ScrollManager {
    fn load_is_disabled(self) -> bool {
        self.data().load_paused_until_user_scroll.get()
            || self.load_is_in_progress()
            || !self.is_initialized()
            || self.jump_is_active()
            || !self.props().allow_history_fetch
    }

    pub(super) fn unloaded_spacer_height(self) -> f64 {
        let height = self.props().unloaded_spacer_height;
        let document = self.viewport().and_then(|viewport| viewport.owner_document());
        document.map_or(height, |document| height * rem_scale(&document))
    }

    /// Whether placeholders show.
    pub(super) fn placeholder_region(self, state: ScrollMetrics) -> ScrollRegion {
        let ScrollMetrics { scroll_top, scroll_height, offset_height } = state;
        let messages = &self.props().messages;
        let spacer = self.unloaded_spacer_height();
        if messages.has_more_before() && scroll_top < spacer && scroll_height > offset_height {
            ScrollRegion::Top
        } else if messages.has_more_after() && scroll_top >= scroll_height - offset_height - spacer {
            ScrollRegion::Bottom
        } else {
            ScrollRegion::None
        }
    }

    fn top_trigger(self) -> f64 {
        let props = self.props();
        if !props.messages.has_more_before() {
            return 0.0;
        }
        let spacer = self.unloaded_spacer_height();
        if props.has_pending_unreads { spacer - UNREAD_LOAD_TRIGGER_LIFT - 2.0 } else { spacer + 500.0 }
    }

    /// Just far enough from the start that nothing is loaded.
    pub(super) fn offset_to_prevent_loading_older(self) -> f64 {
        self.top_trigger() + if self.props().messages.has_more_before() { 2.0 } else { 0.0 }
    }

    pub(super) fn trigger_region(self, state: ScrollMetrics) -> ScrollRegion {
        let ScrollMetrics { scroll_top, scroll_height, offset_height } = state;
        let messages = &self.props().messages;
        if messages.has_more_before() && scroll_top <= self.top_trigger() && scroll_height > offset_height {
            ScrollRegion::Top
        } else if messages.has_more_after()
            && scroll_top >= scroll_height - offset_height - self.unloaded_spacer_height() - 500.0
        {
            ScrollRegion::Bottom
        } else {
            ScrollRegion::None
        }
    }

    /// Who scrolls fast through placeholders is held in them, so that the end is not reached before the messages come.
    fn handle_speed(self, state: ScrollMetrics) {
        if self.jump_is_active() || self.load_is_in_progress() || !self.props().allow_history_fetch {
            return;
        }
        let ScrollMetrics { scroll_top, scroll_height, offset_height } = state;
        let data = self.data();
        let Some(previous) = data.cache_previous_scroll_top.replace(Some(scroll_top)) else { return };
        let delta = scroll_top - previous;
        if delta == 0.0 {
            return;
        }
        let next = match self.placeholder_region(state) {
            ScrollRegion::Top if scroll_top + delta <= 0.0 => self.unloaded_spacer_height() - offset_height,
            ScrollRegion::Bottom if scroll_top + delta >= scroll_height - offset_height => {
                scroll_height - self.unloaded_spacer_height()
            }
            _ => return,
        };
        self.scroll_merge_to(next, None);
        data.cache_previous_scroll_top.set(Some(next));
    }

    pub(super) fn load_where_needed(self, state: ScrollMetrics) {
        if !self.load_is_disabled() {
            match self.trigger_region(state) {
                ScrollRegion::Top => self.load_more(false, false),
                ScrollRegion::Bottom => self.load_more(true, false),
                ScrollRegion::None => {}
            }
        }
        self.handle_speed(state);
    }

    /// Remembers where things are before more messages come.
    fn prepare_load(self, after: bool) {
        let state = self.metrics();
        let data = self.data();
        data.load_prepend_snapshot.set((!after).then_some((state.scroll_top, state.scroll_height)));
        data.load_last_direction.set(Some(if after { Direction::After } else { Direction::Before }));
    }

    fn begin_load(self, after: bool) {
        let data = self.data();
        let visible = self.find_top_visible();
        data.anchor_fetch.set(visible.or_else(|| self.find_load_more_anchor(after)));
        data.anchor_fetch_fallback.set(visible.and_then(|_| self.find_load_more_anchor(after)));
        data.load_scroll_height_before.set(data.cache_scroll_height.get());
        data.cache_previous_scroll_top.set(None);
        data.load_is_active.set(true);
    }

    fn load_more(self, after: bool, user_requested: bool) {
        let props = self.props();
        let channel_id = props.channel.id;
        if !after && props.stores.has_deferred_older_messages(channel_id) {
            if !self.pin_is_at_bottom() || user_requested {
                self.load_deferred_older_when_scroll_settles(user_requested);
            }
            return;
        }
        let (before_id, after_id) = if after { (None, props.messages.last_id()) } else { (props.messages.first(), None) };
        self.prepare_load(after);
        if keyboard_mode_enabled() {
            self.capture_focused_message();
        }
        self.begin_load(after);
        props.stores.fetch_messages(channel_id, before_id, after_id, MAX_MESSAGES_PER_CHANNEL);
    }

    pub(super) fn load_deferred_older_when_scroll_settles(self, user_requested: bool) {
        let timer = Timer::after(DEFERRED_OLDER_SCROLL_SETTLE_MS, move || {
            let data = self.data();
            later(data.deferred_older_timer.take());
            let props = self.props();
            let channel_id = props.channel.id;
            if data.is_disposed.get()
                || !props.stores.has_deferred_older_messages(channel_id)
                || (self.pin_is_at_bottom() && !user_requested)
            {
                return;
            }
            self.prepare_load(false);
            self.begin_load(false);
            props.stores.prepend_deferred_older_messages(channel_id, DEFERRED_OLDER_SLICE_MESSAGES);
            if props.stores.has_deferred_older_messages(channel_id) {
                self.load_deferred_older_when_scroll_settles(false);
            }
        });
        later(self.data().deferred_older_timer.replace(Some(timer)));
    }

    /// The keyboard went past the first or last message.
    pub fn load_more_for_keyboard_navigation(self, after: bool) {
        if self.load_is_in_progress() {
            return;
        }
        self.capture_focused_message();
        self.load_more(after, true);
    }
}
