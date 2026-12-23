// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/boot_state/BootViewport.ts (where the messages of a channel stand)

use base::Id;
use rustc_hash::FxHashMap;
use std::cell::RefCell;

/// Where a list of messages that is on the screen stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelViewport {
    pub at_bottom: bool,
    /// The first message to be seen and how far below the upper edge it begins.
    pub anchor: Option<(Id, f64)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RestoredScroll {
    Bottom,
    Anchor { message_id: Id, offset_px: f64 },
}

thread_local! {
    static RESTORED: RefCell<FxHashMap<Id, RestoredScroll>> = RefCell::default();
}

pub(super) fn remember(channel_id: Id, at_bottom: bool, anchor: Option<(Id, f64)>) {
    let scroll = match anchor {
        _ if at_bottom => RestoredScroll::Bottom,
        Some((message_id, offset_px)) => RestoredScroll::Anchor { message_id, offset_px },
        None => return,
    };
    RESTORED.with_borrow_mut(|all| all.insert(channel_id, scroll));
}

/// Answers once.
pub fn take_restored_scroll(channel_id: Id) -> Option<RestoredScroll> {
    RESTORED.with_borrow_mut(|all| all.remove(&channel_id))
}

/// `None` when the channel is not on the screen.
#[cfg(target_arch = "wasm32")]
pub fn channel_viewport(channel_id: Id) -> Option<ChannelViewport> {
    use view::prelude::*;
    const AT_BOTTOM_TOLERANCE_PX: i32 = 4;
    let scroller = dom::document().query_selector("[data-flx=\"channel.messages.scroller\"]").ok()??;
    let nodes = scroller.query_selector_all(&format!("[data-message-id][data-channel-id=\"{channel_id}\"]")).ok()?;
    if nodes.length() == 0 {
        return None;
    }
    let top = scroller.get_bounding_client_rect().top();
    let anchor = (0..nodes.length()).filter_map(|at| nodes.get(at)?.dyn_into::<web::Element>().ok()).find_map(|node| {
        let rect = node.get_bounding_client_rect();
        let id = node.get_attribute("data-message-id")?.parse().ok()?;
        (rect.bottom() > top).then(|| (id, rect.top() - top))
    });
    let at_bottom = scroller.scroll_top() >= scroller.scroll_height() - scroller.client_height() - AT_BOTTOM_TOLERANCE_PX;
    Some(ChannelViewport { at_bottom, anchor })
}
#[cfg(not(target_arch = "wasm32"))]
pub fn channel_viewport(_channel_id: Id) -> Option<ChannelViewport> {
    None
}
