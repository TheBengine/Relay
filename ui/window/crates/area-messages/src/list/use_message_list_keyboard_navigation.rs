// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useMessageListKeyboardNavigation.ts

//! Arrows, Home and End go through the messages of a list, Enter goes to the buttons of one, Escape leaves.

use base::Id;
use state::message_focus;
use ui_base::scroll_manager::message_node_selectors::{message_id_of, message_selector};
use ui_base::scroller::ScrollerHandle;
use ui_base::state::keyboard_mode;
use ui_base::utils::editable_element::is_editable_element;
use view::prelude::*;
use view::web::{Element, FocusOptions, ScrollIntoViewOptions, ScrollLogicalPosition};

const MESSAGE_ACTION_TARGET_SELECTOR: &str =
    "[data-message-actions=\"true\"] button:not([disabled]):not([aria-hidden=\"true\"])";
const ARROW_KEY_OWNER_SELECTOR: &str = "[role=\"slider\"], [role=\"listbox\"], [role=\"menu\"], [role=\"radiogroup\"], \
    [role=\"tablist\"], [role=\"grid\"], select, video, audio";

/// What a callback does not have stays `None`: then nothing happens there.
#[derive(Clone, Default)]
pub struct MessageListKeyboardNavigation {
    /// `None`: the messages of the whole page.
    pub container: Option<ScrollerHandle>,
    pub channel_id: Option<Id>,
    pub on_focus_message: Option<Callback<Id>>,
    /// `true` for newer messages.
    pub on_load_more: Option<Callback<bool>>,
    pub on_jump_to_newest: Option<Callback>,
    pub has_more_before: bool,
    pub has_more_after: bool,
    pub is_loading_more: bool,
    pub on_escape: Option<Callback>,
    pub on_navigate_past_newest: Option<Callback>,
    pub allow_when_inactive: bool,
    pub enter_message_actions: bool,
}

fn active_element() -> Option<Element> {
    dom::document().active_element()
}

fn focused_message_id() -> Option<Id> {
    message_focus().focused_message_id()
}

impl MessageListKeyboardNavigation {
    fn nodes(&self) -> Vec<HtmlElement> {
        let selector = message_selector(self.channel_id, None);
        let found = match self.container {
            Some(container) => container.viewport().and_then(|viewport| viewport.query_selector_all(&selector).ok()),
            None => dom::document().query_selector_all(&selector).ok(),
        };
        let Some(found) = found else { return Vec::new() };
        (0..found.length()).filter_map(|n| found.item(n)?.dyn_into().ok()).collect()
    }

    fn article(&self, element: Option<&Element>) -> Option<Element> {
        element?.closest(&message_selector(self.channel_id, None)).ok().flatten()
    }

    fn focus_node(&self, node: &HtmlElement) {
        if let Some((id, focus)) = message_id_of(node).zip(self.on_focus_message.as_ref()) {
            focus.call(id);
            if node.contains(active_element().as_deref()) {
                return;
            }
        }
        let options = FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = node.focus_with_options(&options);
        let options = ScrollIntoViewOptions::new();
        options.set_block(ScrollLogicalPosition::Nearest);
        options.set_inline(ScrollLogicalPosition::Nearest);
        node.scroll_into_view_with_scroll_into_view_options(&options);
    }

    fn current_index(&self, nodes: &[HtmlElement]) -> Option<usize> {
        if let Some(article) = self.article(active_element().as_ref()) {
            return nodes.iter().position(|node| **node == article);
        }
        let focused = focused_message_id()?;
        nodes.iter().position(|node| message_id_of(node) == Some(focused))
    }

    fn focus_neighbour(&self, newer: bool) {
        let nodes = self.nodes();
        if nodes.is_empty() {
            return;
        }
        let next = match (self.current_index(&nodes), newer) {
            (Some(index), true) => Some(index + 1),
            (Some(index), false) => index.checked_sub(1),
            (None, true) => Some(0),
            (None, false) => nodes.len().checked_sub(1),
        };
        if let Some(node) = next.and_then(|next| nodes.get(next)) {
            return self.focus_node(node);
        }
        let has_more = if newer { self.has_more_after } else { self.has_more_before };
        let load_more = self.on_load_more.as_ref().filter(|_| has_more && !self.is_loading_more);
        if let Some(load_more) = load_more {
            load_more.call(newer);
        } else if let Some(past_newest) = self.on_navigate_past_newest.as_ref().filter(|_| newer && !has_more) {
            past_newest.run();
        }
    }

    fn focus_edge(&self, newest: bool) {
        if let Some(jump) = self.on_jump_to_newest.as_ref().filter(|_| newest && self.has_more_after) {
            return jump.run();
        }
        let nodes = self.nodes();
        if let Some(node) = if newest { nodes.last() } else { nodes.first() } {
            self.focus_node(node);
        }
    }

    fn can_handle_inside(&self, container: &HtmlElement) -> bool {
        let active = active_element();
        if active.as_ref().is_some_and(|active| container.contains(Some(active))) {
            return true;
        }
        let is_nothing = active.as_ref().is_none_or(|active| {
            **active == **dom::body() || Some(active) == dom::document().document_element().as_ref()
        });
        if !is_nothing {
            return false;
        }
        let has = |id| matches!(container.query_selector(&message_selector(self.channel_id, Some(id))), Ok(Some(_)));
        focused_message_id().is_some_and(has) || (self.allow_when_inactive && keyboard_mode().enabled())
    }

    fn key_down(&self, event: &web::KeyboardEvent) {
        let active = active_element();
        if event.default_prevented() || active.as_ref().is_some_and(is_editable_element) {
            return;
        }
        let key = event.key();
        let is_arrow = matches!(&*key, "ArrowUp" | "ArrowDown");
        let is_edge = matches!(&*key, "Home" | "End");
        let is_activation = key == "Enter";
        if !is_arrow && !is_edge && !is_activation && key != "Escape" {
            return;
        }
        let has_modifier = event.alt_key() || event.ctrl_key() || event.meta_key() || event.shift_key();
        if key != "Escape" && has_modifier {
            return;
        }
        if let Some(container) = self.container {
            if !container.viewport().is_some_and(|container| self.can_handle_inside(&container)) {
                return;
            }
        }
        if is_arrow || is_edge {
            if active.is_some_and(|active| matches!(active.closest(ARROW_KEY_OWNER_SELECTOR), Ok(Some(_)))) {
                return;
            }
            event.prevent_default();
            keyboard_mode().enter(false);
            return if is_arrow { self.focus_neighbour(key == "ArrowDown") } else { self.focus_edge(key == "End") };
        }
        if is_activation {
            let article = self.article(active.as_ref()).filter(|_| self.enter_message_actions);
            let article = article.filter(|article| Some(article) == active.as_ref());
            let target = article.and_then(|article| article.query_selector(MESSAGE_ACTION_TARGET_SELECTOR).ok().flatten());
            if let Some(target) = target {
                let _ = target.unchecked_ref::<HtmlElement>().focus();
                event.prevent_default();
            }
            return;
        }
        if let Some(escape) = &self.on_escape {
            event.prevent_default();
            escape.run();
        }
    }
}

pub fn use_message_list_keyboard_navigation(options: MessageListKeyboardNavigation) {
    let latest = use_ref(MessageListKeyboardNavigation::default);
    let channel_id = options.channel_id;
    latest.set(options);
    use_effect(channel_id, move || {
        Listener::with(&dom::window(), "keydown", Listen::CAPTURE, move |event: web::KeyboardEvent| {
            untracked(|| latest.get().key_down(&event));
        })
    });
}
