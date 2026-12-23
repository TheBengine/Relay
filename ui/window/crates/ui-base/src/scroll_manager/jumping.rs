// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/ScrollManager.ts (jump..., restore..., scrollToUnreadBoundary, focusRequestForMessage)

use super::anchors::{container_layout, offset_top, NEW_MESSAGE_BAR_BUFFER};
use super::message_node_selectors::focus_without_scroll;
use super::{
    is_channel_start_jump_target, resolve_initial_scroll_intent, resolve_jump_target_id, Initial, InitialScrollIntent,
    JumpPreSnap, RestoredScroll, ScrollManager, CENTRE_ALIGNMENT_LIFT, MESSAGE_REVEAL_PADDING,
};
use base::constants::channel_constants::channel_types::{GUILD_STAGE_VOICE, GUILD_VOICE};
use base::Id;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Place {
    Start,
    Center,
}

impl ScrollManager {
    /// Answers a token; everything of an earlier jump is void from here on.
    pub(super) fn jump_begin(self, ticket: Option<u32>) -> u32 {
        let data = self.data();
        data.jump_token.set(data.jump_token.get().wrapping_add(1));
        data.jump_is_active.set(true);
        data.jump_ticket.set(ticket);
        data.jump_token.get()
    }

    fn jump_is_current(self, token: u32) -> bool {
        !self.data().is_disposed.get() && self.data().jump_token.get() == token
    }

    pub(super) fn jump_stop(self, cancel_scroll: bool) {
        let data = self.data();
        data.jump_token.set(data.jump_token.get().wrapping_add(1));
        if cancel_scroll {
            self.scroller().cancel_scroll();
        }
        data.jump_is_active.set(false);
        data.jump_ticket.set(None);
    }

    fn jump_padding(self) -> f64 {
        if self.props().has_pending_unreads { NEW_MESSAGE_BAR_BUFFER } else { MESSAGE_REVEAL_PADDING }
    }

    fn aligned_scroll_top(self, node: &HtmlElement, place: Place, padding: f64, viewport: &HtmlElement) -> f64 {
        let state = self.metrics();
        let rect = node.get_bounding_client_rect();
        let top = state.scroll_top + (rect.top() - viewport.get_bounding_client_rect().top());
        match place {
            Place::Center => {
                let centered = top - (state.offset_height - rect.height()) / 2.0 - CENTRE_ALIGNMENT_LIFT;
                centered.min(top - padding)
            }
            Place::Start => top - padding,
        }
    }

    fn jump_complete(self, focus: Option<&HtmlElement>, token: u32) {
        if !self.jump_is_current(token) {
            return;
        }
        self.jump_stop(false);
        if self.pin_state(self.metrics()).is_pinned {
            self.data().pin_is_at_bottom.set(true);
        }
        if let Some(element) = focus {
            make_focusable(element);
            focus_without_scroll(element);
        }
        self.scroll_handle();
        self.clear_jump_target(false);
    }

    fn clear_jump_target(self, clear_return_target: bool) {
        let props = self.props();
        props.stores.clear_jump_target(props.channel.id, clear_return_target);
    }

    /// Something changed its height while a jump is under way.
    pub(super) fn fix_jump_target(self) {
        let props = self.props();
        let token = self.data().jump_token.get();
        let Some(target) = resolve_jump_target_id(&*props.messages) else {
            if !props.messages.has_more_after() {
                self.scroll_to(f64::MAX, false, None);
            }
            return;
        };
        let Some(element) = self.message_element(target) else {
            let arrived = Callback::new(move |()| self.jump_complete(None, token));
            return self.scroll_to_unread_boundary(Place::Start, Some(arrived), false, Some(token));
        };
        let Some(viewport) = self.viewport() else { return };
        let to = self.aligned_scroll_top(&element, Place::Center, self.jump_padding(), &viewport);
        self.scroll_merge_to(to, Some(Callback::new(move |()| self.jump_complete(Some(&element), token))));
    }

    pub(super) fn scroll_to_unread_boundary(self, place: Place, callback: Option<Callback>, animate: bool, token: Option<u32>) {
        let data = self.data();
        let token = token.unwrap_or_else(|| self.jump_begin(data.jump_ticket.get()));
        let arrived = Callback::new(move |()| {
            if !self.jump_is_current(token) {
                return;
            }
            let data = self.data();
            data.jump_is_active.set(false);
            data.jump_ticket.set(None);
            self.set_anchor_automatic(self.find_top_visible());
            if let Some(callback) = &callback {
                callback.run();
            }
            if self.jump_is_current(token) {
                data.jump_token.set(data.jump_token.get().wrapping_add(1));
            }
            self.scroll_handle();
        });
        data.pin_is_at_bottom.set(false);
        data.jump_is_active.set(animate);
        let viewport = self.viewport();
        let divider = viewport.as_ref().and_then(|viewport| viewport.owner_document()?.get_element_by_id("new-messages-bar"));
        let to = match (&viewport, divider) {
            (Some(viewport), Some(divider)) => {
                self.aligned_scroll_top(divider.unchecked_ref(), place, NEW_MESSAGE_BAR_BUFFER, viewport)
            }
            _ => self.offset_to_prevent_loading_older(),
        };
        self.scroll_to(to, animate, Some(arrived));
    }

    /// The messages are there for the first time.
    pub(super) fn restore_initial(self) {
        if self.is_initialized() {
            return;
        }
        self.apply_initial_position();
        let props = self.props();
        if props.stores.has_deferred_older_messages(props.channel.id) {
            props.stores.after_boot_reveal(Box::new(move || {
                if !self.data().is_disposed.get() {
                    self.load_deferred_older_when_scroll_settles(false);
                }
            }));
        }
    }

    fn apply_initial_position(self) {
        let props = self.props();
        let remembered = match self.data().initial.replace(Initial::Done) {
            Initial::Pending(remembered) => remembered,
            Initial::Done => None,
        };
        let restored = props.stores.take_restored_scroll(props.channel.id);
        if let Some(target) = resolve_jump_target_id(&*props.messages) {
            return self.align_to_message(target, false, JumpPreSnap::None);
        }
        if restored.is_some_and(|restored| self.apply_restored_scroll(restored)) {
            return;
        }
        let is_voice = matches!(props.channel.kind, GUILD_VOICE | GUILD_STAGE_VOICE);
        match resolve_initial_scroll_intent(is_voice, remembered, props.has_pending_unreads) {
            InitialScrollIntent::UnreadBoundary => self.scroll_to_unread_boundary(Place::Start, None, false, None),
            InitialScrollIntent::SavedOffset(saved) => {
                self.scroll_to(saved + self.unloaded_spacer_height(), false, Some(self.handle()));
            }
            InitialScrollIntent::Bottom => self.scroll_set_to_bottom(false),
        }
    }

    fn apply_restored_scroll(self, restored: RestoredScroll) -> bool {
        let RestoredScroll::Anchor { message_id, offset_px } = restored else {
            self.scroll_set_to_bottom(false);
            return true;
        };
        let (Some(viewport), Some(element)) = (self.viewport(), self.message_element(message_id)) else { return false };
        let offset = element.get_bounding_client_rect().top() - viewport.get_bounding_client_rect().top();
        self.data().pin_is_at_bottom.set(false);
        self.scroll_to(dom::scroll_top(&viewport) + offset - offset_px, false, Some(self.handle()));
        true
    }

    /// While only placeholders show, the end of them does.
    pub(super) fn apply_placeholder_position(self) {
        if self.props().messages.jump().destination_id.is_none() {
            self.scroll_to(f64::MAX, false, None);
        }
    }

    pub(super) fn align_to_message(self, message_id: Id, animate: bool, pre_snap: JumpPreSnap) {
        let Some(viewport) = self.viewport() else { return };
        let data = self.data();
        let props = self.props();
        let messages = &*props.messages;
        let jump = messages.jump();
        let highlight = jump
            .destination_id
            .filter(|_| jump.highlight && !is_channel_start_jump_target(messages, jump.destination_id));
        props.handle_jump_highlight.call((highlight, jump.ticket));
        data.pin_is_at_bottom.set(false);
        let token = self.jump_begin(Some(jump.ticket));
        if is_channel_start_jump_target(messages, Some(message_id)) {
            return self.scroll_to(0.0, false, Some(Callback::new(move |()| self.jump_complete(None, token))));
        }
        let element = self.message_element(message_id);
        let arrived = Callback::new(with!((element) move |()| self.jump_complete(element.as_ref(), token)));
        let Some(element) = element else {
            return self.scroll_to_unread_boundary(Place::Center, Some(arrived), animate, Some(token));
        };
        match pre_snap {
            JumpPreSnap::Start => self.scroll_to(0.0, false, None),
            JumpPreSnap::End => self.scroll_to(f64::MAX, false, None),
            JumpPreSnap::None => {}
        }
        let to = self.aligned_scroll_top(&element, Place::Center, self.jump_padding(), &viewport);
        data.anchor_focus.set(self.anchor_data(message_id, to, None, None));
        self.scroll_to(to, animate, Some(arrived));
    }

    /// The user scrolls: a jump under way ends where it is.
    pub(super) fn handle_user_intent(self) {
        let data = self.data();
        if data.is_disposed.get() || !self.jump_is_active() {
            return;
        }
        self.jump_stop(false);
        data.pin_is_scrolling_programmatically.set(false);
        self.clear_jump_target(false);
        let pinned = self.pin_state(self.metrics()).is_pinned;
        data.pin_is_at_bottom.set(pinned);
        self.set_anchor_automatic(if pinned { None } else { self.find_top_visible() });
        self.scroll_handle();
    }

    /// Back to the message a reply was followed from; false when there is none in this channel.
    pub fn jump_return_to_origin(self) -> bool {
        let data = self.data();
        if data.is_disposed.get() {
            return false;
        }
        let props = self.props();
        let channel = props.channel;
        let jump = props.messages.jump();
        let Some(message_id) = jump.return_message_id else { return false };
        if jump.return_channel_id.is_some_and(|id| id != channel.id) {
            self.clear_jump_target(true);
            return false;
        }
        let location = rx::untracked(|| props.stores.location());
        let guild_id = jump.return_guild_id.or(location.guild_id).or(channel.guild_id);
        self.jump_stop(true);
        data.pin_is_scrolling_programmatically.set(false);
        self.clear_jump_target(true);
        if location.channel_id == Some(channel.id) && location.message_id == Some(message_id) {
            props.stores.jump_to_message(channel.id, message_id);
        } else {
            props.stores.set_pending_jump(channel.id, message_id);
            props.stores.navigate_to_message(guild_id, channel.id, message_id);
        }
        true
    }

    /// Ends a jump; false when there was none.
    pub fn jump_cancel(self) -> bool {
        let data = self.data();
        if data.is_disposed.get()
            || (!self.jump_is_active() && self.props().messages.jump().destination_id.is_none())
        {
            return false;
        }
        self.jump_stop(true);
        data.pin_is_scrolling_programmatically.set(false);
        self.clear_jump_target(false);
        self.scroll_handle();
        true
    }

    /// Gives a message the focus and shows it with room around it.
    pub fn focus_message(self, message_id: Id) {
        let data = self.data();
        if data.is_disposed.get() || !self.is_initialized() {
            return;
        }
        let (Some(element), Some(viewport)) = (self.message_element(message_id), self.viewport()) else { return };
        let top = offset_top(&element, container_layout(&viewport));
        let height = f64::from(element.offset_height());
        let state = self.metrics();
        let (top_padding, bottom_padding) = (80.0, 120.0);
        let to = if top < state.scroll_top + top_padding {
            Some(top + height - state.offset_height + bottom_padding)
        } else if top + height > state.scroll_top + state.offset_height - bottom_padding {
            Some(top - top_padding)
        } else {
            None
        };
        let to = to.map(|to| to.min(state.scroll_height - state.offset_height).max(0.0));
        if let Some(to) = to {
            self.scroll_to(to, false, None);
        }
        if let Some(anchor) = self.anchor_data(message_id, to.unwrap_or(state.scroll_top), None, None) {
            data.anchor_focus.set(Some(anchor));
        }
        make_focusable(&element);
        focus_without_scroll(&element);
    }
}

fn make_focusable(element: &HtmlElement) {
    if element.tab_index() < 0 {
        element.set_tab_index(-1);
    }
}
