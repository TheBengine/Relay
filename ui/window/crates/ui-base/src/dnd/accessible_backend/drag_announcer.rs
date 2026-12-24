// SPDX-License-Identifier: AGPL-3.0-or-later
// From react-dnd-accessible-backend 2.1: DragAnnouncer.js, util/AnnouncementMessages.js

use super::live_announcer::announce;
use view::prelude::*;
use view::web::Element;

/// The name of an element for a screen reader; `data-dnd-name` goes first.
fn get_node_description(node: &Element) -> Option<String> {
    node.get_attribute("data-dnd-name")
        .or_else(|| node.get_attribute("aria-label"))
        .or_else(|| node.dyn_ref::<HtmlElement>().map(HtmlElement::inner_text))
}

fn label(node: Option<&Element>, id: &str) -> String {
    node.and_then(get_node_description).unwrap_or_else(|| id.to_owned())
}

pub(super) fn announce_drag(node: &Element, id: &str) {
    announce(&format!("Picked up {}", label(Some(node), id)));
}
pub(super) fn announce_hover(node: &Element, id: &str) {
    announce(&format!("Over {}", label(Some(node), id)));
}
pub(super) fn announce_drop(node: Option<&Element>, id: &str) {
    announce(&format!("Dropped {}", label(node, id)));
}
pub(super) fn announce_cancel(node: Option<&Element>, id: &str) {
    announce(&format!("Stopped dragging {}", label(node, id)));
}
