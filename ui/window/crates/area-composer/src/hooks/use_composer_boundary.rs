// SPDX-License-Identifier: AGPL-3.0-or-later
// From the part of LexicalChannelTextareaContent.tsx that watches its own height

use base::Id;
use state::component_bus as bus;
use state::messaging_messages;
use view::prelude::*;

const MESSAGE_SCROLLER_SELECTOR: &str = "[data-flx=\"channel.messages.scroller\"][data-fluxer-scroll-container=\"true\"]";
const MESSAGE_SCROLLER_BOTTOM_THRESHOLD: i32 = 16;

fn get_active_message_scroller() -> Option<web_sys::Element> {
    dom::document().query_selector(MESSAGE_SCROLLER_SELECTOR).ok().flatten()
}

fn is_message_scroller_near_bottom(scroller: &web_sys::Element) -> bool {
    scroller.scroll_height() <= scroller.scroll_top() + scroller.client_height() + MESSAGE_SCROLLER_BOTTOM_THRESHOLD
}

/// Files or a sticker make the composer higher. Whoever was at the bottom stays there, also when newer messages are not
/// loaded.
pub fn use_composer_boundary(channel_id: Id, has_attachments: bool, has_pending_sticker: bool) {
    let was_at_bottom = use_ref(|| true);
    let previous = use_ref(|| (has_attachments, has_pending_sticker));
    use_effect((), move || {
        let scroller = get_active_message_scroller()?;
        was_at_bottom.set(is_message_scroller_near_bottom(&scroller));
        let on_scroll = with!((scroller) move |_: web_sys::Event| was_at_bottom.set(is_message_scroller_near_bottom(&scroller)));
        Some(Listener::with(&scroller, "scroll", Listen::PASSIVE, on_scroll))
    });
    use_effect((has_attachments, has_pending_sticker), move || {
        let has_changed = previous.get() != (has_attachments, has_pending_sticker);
        let has_more_after = || rx::untracked(|| messaging_messages().get_messages(channel_id).has_more_after);
        if was_at_bottom.get() && has_changed && has_more_after() {
            bus::FORCE_JUMP_TO_PRESENT.dispatch(channel_id);
        }
        previous.set((has_attachments, has_pending_sticker));
        if let Some(scroller) = get_active_message_scroller() {
            was_at_bottom.set(is_message_scroller_near_bottom(&scroller));
        }
    });
}
