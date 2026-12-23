// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelMessages.tsx: which message of the column has the focus

use super::super::channel_message_focus_target::{
    resolve_bottommost_focusable_message_id, resolve_topmost_focusable_message_id, MessageFocusCandidate,
};
use base::Id;
use state::message_focus;
use ui_base::accessibility::{find_tabbable_outside, register_jump_section_focus_handler, tabbable_elements};
use ui_base::scroll_manager::message_node_selectors::{message_id_of, message_selector};
use ui_base::scroll_manager::ScrollManager;
use ui_base::scroller::Reveal;
use ui_base::state::keyboard_mode;
use view::prelude::*;
use view::web::{Element, Node as DomNode};

const TAB_ENTRY_WINDOW_MS: f64 = 100.0;

#[derive(Clone, Copy, PartialEq)]
pub struct ListFocus {
    pub manager: ScrollManager,
    pub channel_id: Id,
    /// `scrollerInnerRef`
    pub inner: Ref<Option<HtmlElement>>,
    pub is_inside: State<bool>,
    last_message: Ref<Option<HtmlElement>>,
    last_tab_at: Ref<f64>,
    newest_after_jump: Ref<bool>,
}

fn now() -> f64 {
    dom::window().performance().map_or(0.0, |clock| clock.now())
}

struct Visible {
    candidates: Vec<MessageFocusCandidate>,
    top: f64,
    bottom: f64,
}

pub fn use_list_focus(manager: ScrollManager, channel_id: Id) -> ListFocus {
    let focus = ListFocus {
        manager,
        channel_id,
        inner: use_ref(|| None),
        is_inside: use_state(|| false),
        last_message: use_ref(|| None),
        last_tab_at: use_ref(|| 0.0),
        newest_after_jump: use_ref(|| false),
    };
    use_effect(focus.channel_id, move || {
        focus.inner.get().map(|inner| register_jump_section_focus_handler(&inner, move || focus.focus_list()))
    });
    use_effect((), move || {
        Listener::with(&dom::window(), "keydown", Listen::CAPTURE, move |event: web::KeyboardEvent| {
            if event.key() == "Tab" {
                focus.last_tab_at.set(now());
            }
        })
    });
    focus
}

impl ListFocus {
    fn selector(self) -> String {
        message_selector(Some(self.channel_id), None)
    }

    fn message_nodes(self) -> Vec<HtmlElement> {
        let found = self.inner.get().and_then(|inner| inner.query_selector_all(&self.selector()).ok());
        let Some(found) = found else { return Vec::new() };
        (0..found.length()).filter_map(|n| found.item(n)?.dyn_into().ok()).collect()
    }

    pub fn contains_focus(self) -> bool {
        self.inner.get().is_some_and(|inner| inner.contains(dom::document().active_element().as_deref()))
    }

    fn visible_candidates(self) -> Option<Visible> {
        let area = self.manager.viewport()?.get_bounding_client_rect();
        let candidate = |node: &HtmlElement| {
            let rect = node.get_bounding_client_rect();
            Some(MessageFocusCandidate {
                message_id: message_id_of(node)?,
                top: rect.top(),
                bottom: rect.bottom(),
                height: rect.height(),
            })
        };
        let candidates: Vec<_> = self.message_nodes().iter().filter_map(candidate).collect();
        Some(Visible { candidates, top: area.top(), bottom: area.bottom() })
    }

    fn focus_edge_of(self, visible: Option<Visible>, bottom: bool) -> bool {
        let Some(visible) = visible else { return false };
        let resolve = if bottom { resolve_bottommost_focusable_message_id } else { resolve_topmost_focusable_message_id };
        let Some(id) = resolve(&visible.candidates, visible.top, visible.bottom) else { return false };
        self.manager.focus_message(id);
        self.contains_focus()
    }

    /// `focusVisibleMessage`: the first message shown, or the last.
    pub fn focus_visible(self, bottom: bool) -> bool {
        self.focus_edge_of(self.visible_candidates(), bottom)
    }

    /// The message that had the focus before if it is still shown, or else the last one shown.
    pub fn focus_list(self) -> bool {
        let remembered = self.last_message.get().filter(|node| node.is_connected());
        let remembered = remembered.and_then(|node| message_id_of(&node));
        let visible = self.visible_candidates();
        let is_shown = visible.as_ref().is_some_and(|visible| {
            let found = visible.candidates.iter().find(|candidate| Some(candidate.message_id) == remembered);
            found.is_some_and(|found| found.bottom > visible.top && found.top < visible.bottom)
        });
        if let Some(id) = remembered.filter(|_| is_shown) {
            self.manager.focus_message(id);
            return self.contains_focus();
        }
        self.focus_edge_of(visible, true)
    }

    pub fn on_focus(self, event: &FocusEvent) {
        self.is_inside.set(true);
        let list = event.current_target();
        let Some(target) = event.target_element() else { return };
        if target == list {
            self.focus_list();
            return;
        }
        let article = target.closest(&self.selector()).ok().flatten();
        if let Some(article) = &article {
            self.last_message.set(article.clone().dyn_into().ok());
        }
        let entered_by_tab = now() - self.last_tab_at.get() < TAB_ENTRY_WINDOW_MS;
        let came_from_outside = !comes_from(event, &list);
        if entered_by_tab && came_from_outside && Some(target) != article {
            self.focus_list();
        }
    }

    pub fn on_blur(self, event: &FocusEvent) {
        if !comes_from(event, &event.current_target()) {
            self.is_inside.set(false);
        }
    }

    /// Tab stays inside a message until its last button, and then leaves the column.
    pub fn on_key_down(self, event: &KeyboardEvent) {
        if event.key() != "Tab" || event.alt_key() || event.ctrl_key() || event.meta_key() {
            return;
        }
        let Some(active) = dom::document().active_element() else { return };
        let Some(article) = active.closest(&self.selector()).ok().flatten() else { return };
        let inside = tabbable_elements(&article);
        let is_active = |element: Option<&HtmlElement>| element.is_some_and(|element| **element == active);
        let list = event.current_target();
        let target = match (event.shift_key(), active == article) {
            (true, true) => find_tabbable_outside(&list, false),
            (true, false) if is_active(inside.first()) => article.dyn_into().ok(),
            (false, true) if inside.is_empty() => find_tabbable_outside(&list, true),
            (false, false) if is_active(inside.last()) => find_tabbable_outside(&list, true),
            _ => None,
        };
        if let Some(target) = target {
            event.prevent_default();
            let _ = target.focus();
        }
    }

    pub fn focus_newest_after_jump(self) {
        self.newest_after_jump.set(true);
    }

    /// The messages were drawn anew: gives the focus to the newest after a jump there, or to another message when
    /// the one that had it is gone.
    pub fn after_messages_changed(self, has_more_after: bool) {
        if self.newest_after_jump.get() && !has_more_after {
            self.newest_after_jump.set(false);
            view::next_frame(move || {
                if let Some(newest) = self.message_nodes().last().and_then(|node| message_id_of(node)) {
                    self.manager.focus_message(newest);
                }
            });
            return;
        }
        let is_lost = self.last_message.with(|node| node.as_ref().is_some_and(|node| !node.is_connected()));
        if !is_lost || !keyboard_mode().enabled() {
            return;
        }
        if dom::document().active_element().is_some_and(|active| *active != **dom::body()) {
            return;
        }
        self.last_message.set(None);
        view::next_frame(move || {
            self.focus_visible(true);
        });
    }

    pub fn reveal_node(self, node: &HtmlElement) {
        let Some(viewport) = self.manager.viewport() else { return };
        let (target, area) = (node.get_bounding_client_rect(), viewport.get_bounding_client_rect());
        if target.top() < area.top() || target.bottom() > area.bottom() {
            self.manager.scroller().reveal_element(node, Reveal { padding: 80.0, ..Reveal::default() });
            self.manager.scroll_handle();
        }
    }

    pub fn on_message_edit(self, node: &HtmlElement) {
        if self.manager.viewport().is_none() || self.manager.pin_is_at_bottom() {
            return;
        }
        let focused = message_focus().focused_message_id();
        let has_focus = message_focus().focused_channel_id() == Some(self.channel_id)
            && focused.is_some()
            && message_id_of(node) == focused;
        if keyboard_mode().enabled() && has_focus {
            return;
        }
        self.reveal_node(node);
    }
}

/// Is the other element of a change of focus inside `list` too?
fn comes_from(event: &FocusEvent, list: &Element) -> bool {
    let other = event.related_target().and_then(|other| other.dyn_into::<DomNode>().ok());
    other.is_some_and(|other| list.contains(Some(&other)))
}
