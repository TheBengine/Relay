// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/utils/ScrollManager.ts (layout..., anchor...)

use crate::accessibility::focus_without_scrolling;
use super::message_node_selectors::{find_message_element, message_id_of};
use super::{AnchorData, ScrollManager, ScrollMetrics, ScrollRegion, MESSAGE_REVEAL_PADDING};
use crate::scroller::Reveal;
use crate::state::keyboard_mode;
use base::constants::limit_constants::NEW_MESSAGES_BAR_BUFFER;
use base::Id;
use view::prelude::*;

/// Of the scrolling element; measured once for many messages.
#[derive(Clone, Copy)]
pub(super) struct ContainerLayout {
    rect_top: f64,
    scroll_top: f64,
}

pub(super) const NEW_MESSAGE_BAR_BUFFER: f64 = NEW_MESSAGES_BAR_BUFFER as f64;

pub(super) fn container_layout(container: &HtmlElement) -> ContainerLayout {
    ContainerLayout { rect_top: container.get_bounding_client_rect().top(), scroll_top: dom::scroll_top(container) }
}

pub(super) fn offset_top(element: &HtmlElement, layout: ContainerLayout) -> f64 {
    layout.scroll_top + (element.get_bounding_client_rect().top() - layout.rect_top)
}

pub(super) fn keyboard_mode_enabled() -> bool {
    rx::untracked(|| keyboard_mode().enabled())
}

impl ScrollManager {
    pub(super) fn metrics(self) -> ScrollMetrics {
        let state = self.scroller().metrics();
        ScrollMetrics {
            scroll_top: state.scroll_top,
            scroll_height: state.scroll_height,
            offset_height: state.offset_height,
        }
    }

    pub fn message_element(self, message_id: Id) -> Option<HtmlElement> {
        find_message_element(&self.viewport()?, self.props().channel.id, message_id)
    }

    fn layout(self) -> Option<ContainerLayout> {
        self.viewport().as_ref().map(container_layout)
    }

    pub(super) fn anchor_data(self, id: Id, scroll_top: f64, clamp_to: Option<f64>, layout: Option<ContainerLayout>) -> Option<AnchorData> {
        let element = self.message_element(id)?;
        let layout = layout.or_else(|| self.layout())?;
        let offset_height = f64::from(element.offset_height());
        let offset_top = offset_top(&element, layout);
        let offset_from_top = offset_top - scroll_top;
        let offset_from_top = clamp_to.map_or(offset_from_top, |to| offset_from_top.min(to).max(-offset_height));
        Some(AnchorData { id, offset_from_top, offset_top, offset_height, clamped: clamp_to.is_some() })
    }

    pub(super) fn set_anchor_automatic(self, anchor: Option<AnchorData>) {
        self.data().anchor_automatic.set(anchor);
    }

    /// The channel's start counts as the message with the channel's id.
    pub(super) fn find_top_visible(self) -> Option<AnchorData> {
        let props = self.props();
        let ScrollMetrics { scroll_top, .. } = self.metrics();
        let layout = self.layout();
        let buffer = if props.has_pending_unreads && scroll_top >= NEW_MESSAGE_BAR_BUFFER { NEW_MESSAGE_BAR_BUFFER } else { 0.0 };
        let count = props.messages.len();
        let start = self.anchor_data(props.channel.id, scroll_top, None, layout);
        if let Some(start) = start.filter(|start| start.offset_top >= scroll_top + buffer || count == 0) {
            return Some(start);
        }
        for index in 0..count {
            let Some(id) = props.messages.id_at(index) else { break };
            let anchor = self.anchor_data(id, scroll_top, None, layout);
            if let Some(anchor) = anchor.filter(|a| a.offset_top >= scroll_top + buffer || index + 1 == count) {
                return Some(anchor);
            }
        }
        None
    }

    /// The outermost message on the side that stays.
    pub(super) fn find_load_more_anchor(self, from_start: bool) -> Option<AnchorData> {
        let props = self.props();
        let scroll_top = self.metrics().scroll_top;
        let layout = self.layout();
        let count = props.messages.len();
        (0..count).find_map(|place| {
            let index = if from_start { place } else { count - 1 - place };
            self.anchor_data(props.messages.id_at(index)?, scroll_top, None, layout)
        })
    }

    /// The first anchor whose message is on the page, and the position that puts it back.
    pub(super) fn anchor_fix(self) -> Option<(HtmlElement, f64)> {
        let data = self.data();
        let layout = self.layout()?;
        let loading = self.load_is_in_progress();
        let fetched = |anchor: Option<AnchorData>| anchor.filter(|_| !loading);
        [
            data.anchor_focus.get(),
            fetched(data.anchor_fetch.get()),
            fetched(data.anchor_fetch_fallback.get()),
            data.anchor_automatic.get(),
        ]
        .into_iter()
        .flatten()
        .find_map(|anchor| {
            let element = self.message_element(anchor.id)?;
            let corrected = (offset_top(&element, layout) - anchor.offset_from_top).max(0.0);
            Some((element, corrected))
        })
    }

    pub(super) fn fix_scroll_position(self) {
        let data = self.data();
        let Some((node, corrected)) = self.anchor_fix() else { return self.scroll_handle() };
        if data.anchor_focus.get().is_some() {
            if self.pin_is_at_bottom() {
                self.scroll_to(f64::MAX, false, Some(self.handle()));
            } else {
                self.scroll_merge_to(corrected, Some(self.handle()));
            }
            self.reveal(&node);
            if keyboard_mode_enabled() {
                if let Some(element) = data.anchor_focus.get().and_then(|focus| self.message_element(focus.id)) {
                    focus_without_scrolling(&element);
                }
            }
            if !self.load_is_in_progress() {
                data.anchor_focus.set(None);
            }
        } else {
            self.scroll_merge_to(corrected, Some(self.handle()));
        }
        if !self.load_is_in_progress() {
            data.anchor_fetch.set(None);
            data.anchor_fetch_fallback.set(None);
        }
    }

    pub(super) fn reveal(self, node: &HtmlElement) {
        if self.viewport().is_some() {
            let padding = MESSAGE_REVEAL_PADDING + self.props().extra_list_padding;
            self.scroller().reveal_element(node, Reveal { padding, callback: Some(self.handle()), ..Reveal::default() });
        }
    }

    pub(super) fn has_any_anchor(self) -> bool {
        let data = self.data();
        data.anchor_focus.get().is_some()
            || data.anchor_fetch.get().is_some()
            || data.anchor_fetch_fallback.get().is_some()
            || data.anchor_automatic.get().is_some()
    }

    pub(super) fn update_focus_anchor(self, id: Option<Id>, scroll_top: f64, offset_height: f64, layout: Option<ContainerLayout>) {
        let data = self.data();
        if let Some(id) = id {
            data.anchor_focus.set(self.anchor_data(id, scroll_top, None, layout));
        }
        if let Some(anchor) = data.anchor_focus.get() {
            if anchor.offset_from_top >= offset_height || scroll_top > anchor.offset_top + anchor.offset_height {
                data.anchor_focus.set(None);
            }
        }
    }

    fn update_fetch_anchors(self, metrics: ScrollMetrics, layout: Option<ContainerLayout>) {
        let data = self.data();
        let clamp_to = (self.placeholder_region(metrics) != ScrollRegion::None).then_some(metrics.offset_height);
        for anchor in [&data.anchor_fetch, &data.anchor_fetch_fallback] {
            if let Some(known) = anchor.get() {
                anchor.set(self.anchor_data(known.id, metrics.scroll_top, clamp_to, layout));
            }
        }
    }

    pub(super) fn update_automatic_anchor(self, scroll_top: f64, layout: Option<ContainerLayout>) {
        if let Some(anchor) = self.data().anchor_automatic.get().filter(|_| self.viewport().is_some()) {
            self.set_anchor_automatic(self.anchor_data(anchor.id, scroll_top, None, layout));
        }
    }

    /// Where every anchor is just before the page changes.
    pub(super) fn update_anchors(self, focus_id: Option<Id>) {
        let metrics = self.metrics();
        let layout = self.layout();
        self.data().pin_pre_update_state.set(Some(self.pin_state(metrics)));
        self.update_focus_anchor(focus_id, metrics.scroll_top, metrics.offset_height, layout);
        if layout.is_some() {
            self.update_fetch_anchors(metrics, layout);
        }
        self.update_automatic_anchor(metrics.scroll_top, layout);
    }

    /// The message that has the focus, not something inside it.
    pub(super) fn capture_focused_message(self) {
        let focused = || {
            let active = dom::document().active_element()?;
            let id = self.viewport()?.contains(Some(&active)).then(|| message_id_of(&active))??;
            self.anchor_data(id, self.metrics().scroll_top, None, None)
        };
        if let Some(anchor) = focused() {
            self.data().anchor_focus.set(Some(anchor));
        }
    }
}
