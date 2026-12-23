// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageNodeSelectors.ts

use base::Id;
use view::prelude::*;

pub const CHANNEL_MESSAGE_ID_PREFIX: &str = "chat-messages";

pub fn get_message_selector(channel: Option<Id>, message: Option<Id>) -> String {
    let part = |name: &str, id: Option<Id>| match id {
        Some(id) => format!("[{name}=\"{id}\"]"),
        None => format!("[{name}]"),
    };
    part("data-channel-id", channel) + &part("data-message-id", message)
}

pub fn find_message_element(
    document: Option<&web::Document>,
    viewport: Option<&HtmlElement>,
    channel: Id,
    message: Id,
) -> Option<HtmlElement> {
    let by_id = document.and_then(|page| page.get_element_by_id(&format!("{CHANNEL_MESSAGE_ID_PREFIX}-{channel}-{message}")));
    let found = by_id.or_else(|| viewport?.query_selector(&get_message_selector(Some(channel), Some(message))).ok()?);
    found?.dyn_into().ok()
}

/// The message around an element.
pub fn enclosing_message(element: &web::Element) -> Option<HtmlElement> {
    let selector = format!("[role=\"article\"]{}", get_message_selector(None, None));
    element.closest(&selector).ok()??.dyn_into().ok()
}

pub fn focus_enclosing_message() -> bool {
    let Some(active) = dom::document().active_element() else { return false };
    let Some(article) = enclosing_message(&active) else { return false };
    if article.is_same_node(Some(active.as_ref())) {
        return false;
    }
    let options = web::FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = article.focus_with_options(&options);
    true
}
