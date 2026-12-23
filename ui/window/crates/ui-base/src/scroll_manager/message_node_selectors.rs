// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/MessageNodeSelectors.ts

use crate::state::keyboard_mode;
use base::Id;
use view::prelude::*;
use view::web::Element;

pub const CHANNEL_MESSAGE_ID_PREFIX: &str = "chat-messages";

/// `id=` of a message's element.
pub fn message_element_id(channel_id: Id, message_id: Id) -> String {
    format!("{CHANNEL_MESSAGE_ID_PREFIX}-{channel_id}-{message_id}")
}

/// Any channel or any message with `None`.
pub fn message_selector(channel_id: Option<Id>, message_id: Option<Id>) -> String {
    let part = |name: &str, id: Option<Id>| match id {
        Some(id) => format!("[data-{name}-id=\"{id}\"]"),
        None => format!("[data-{name}-id]"),
    };
    part("channel", channel_id) + &part("message", message_id)
}

pub fn find_message_element(viewport: &HtmlElement, channel_id: Id, message_id: Id) -> Option<HtmlElement> {
    viewport
        .owner_document()
        .and_then(|document| document.get_element_by_id(&message_element_id(channel_id, message_id)))
        .or_else(|| viewport.query_selector(&message_selector(Some(channel_id), Some(message_id))).ok().flatten())
        .map(|element| element.unchecked_into())
}

/// `data-message-id` of an element.
pub fn message_id_of(element: &Element) -> Option<Id> {
    Id::parse(&element.get_attribute("data-message-id")?)
}

fn enclosing_message(element: &Element) -> Option<HtmlElement> {
    let article = element.closest(&format!("[role=\"article\"]{}", message_selector(None, None))).ok().flatten()?;
    Some(article.unchecked_into())
}

pub fn focus_enclosing_message() -> bool {
    let Some(active) = dom::document().active_element() else { return false };
    let Some(article) = enclosing_message(&active).filter(|article| **article != active) else { return false };
    focus_without_scroll(&article);
    true
}

pub(super) fn focus_without_scroll(element: &HtmlElement) {
    let options = web::FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = element.focus_with_options(&options);
}

/// Where the focus goes back to when what `anchor` opened closes: the message
/// around it, while the keyboard is used, also when its element was made anew.
pub fn enclosing_message_return_focus(anchor: impl Fn() -> Option<Element> + 'static) -> Callback<(), Option<HtmlElement>> {
    let message = std::cell::RefCell::new(None::<HtmlElement>);
    Callback::new(move |()| {
        let mut message = message.borrow_mut();
        if let Some(found) = anchor().as_ref().and_then(enclosing_message) {
            *message = Some(found);
        }
        if let Some(gone) = message.as_ref().filter(|message| !message.is_connected() && !message.id().is_empty()) {
            if let Some(again) = dom::document().get_element_by_id(&gone.id()) {
                *message = Some(again.unchecked_into());
            }
        }
        message.clone().filter(|message| rx::untracked(|| keyboard_mode().enabled()) && message.is_connected())
    })
}
