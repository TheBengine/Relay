// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useRovingFocusList.ts

use super::text_entry_element_policy::is_text_entry;
use view::prelude::*;
use view::web::{Element, NodeList};
use view::MutationWatch;

/// `RovingFocus { enabled, ..RovingFocus::new("[data-item]") }`.
#[derive(Clone, Copy, PartialEq)]
pub struct RovingFocus {
    pub focusable_selector: &'static str,
    pub restore_focus_on_window_focus: bool,
    pub enabled: bool,
}
impl RovingFocus {
    pub const fn new(focusable_selector: &'static str) -> Self {
        Self { focusable_selector, restore_focus_on_window_focus: true, enabled: true }
    }
}

const ROVING_MANAGED_ATTR: &str = "data-roving-focus-managed";

fn is_disabled_element(element: &HtmlElement) -> bool {
    match js_sys::Reflect::get(element, &"disabled".into()).ok().and_then(|disabled| disabled.as_bool()) {
        Some(disabled) => disabled,
        None => element.get_attribute("aria-disabled").as_deref() == Some("true"),
    }
}

fn focusable_elements(container: &HtmlElement, selector: &str) -> Vec<HtmlElement> {
    let Ok(found) = container.query_selector_all(selector) else { return Vec::new() };
    let found = (0..found.length()).filter_map(|index| found.item(index)).map(JsCast::unchecked_into);
    found.filter(|element| !is_disabled_element(element)).collect()
}

fn is_selected_element(element: &HtmlElement) -> bool {
    element.get_attribute("aria-current").as_deref() == Some("page")
        || element.get_attribute("aria-selected").as_deref() == Some("true")
}

fn has_focusable_node(nodes: &NodeList, selector: &str) -> bool {
    let elements = (0..nodes.length()).filter_map(|index| nodes.item(index)?.dyn_into::<HtmlElement>().ok());
    elements.into_iter().any(|element| {
        element.matches(selector).unwrap_or(false) || matches!(element.query_selector(selector), Ok(Some(_)))
    })
}

/// Tab stops at one of them; the arrows go through the rest.
fn apply_tab_indices(focusable: &[HtmlElement], active: usize) {
    let active = if active < focusable.len() { active } else { 0 };
    for (index, element) in focusable.iter().enumerate() {
        let desired = if index == active { "0" } else { "-1" };
        if !element.has_attribute(ROVING_MANAGED_ATTR) {
            let _ = element.set_attribute(ROVING_MANAGED_ATTR, "");
        }
        if element.get_attribute("tabindex").as_deref() != Some(desired) {
            let _ = element.set_attribute("tabindex", desired);
        }
    }
}

#[derive(Clone, Copy)]
struct Roving {
    latest: Ref<RovingFocus>,
    last_focused: Ref<Option<usize>>,
    cache: Ref<Option<(HtmlElement, &'static str, Vec<HtmlElement>)>>,
}

fn closest_place(focusable: &[HtmlElement], from: &Element, selector: &str) -> Option<usize> {
    let target = from.closest(selector).ok()??;
    focusable.iter().position(|element| **element == target)
}

impl Roving {
    fn focusable(self, container: &HtmlElement) -> Vec<HtmlElement> {
        let selector = self.latest.get().focusable_selector;
        let cached = self.cache.with(|cache| match cache {
            Some((node, known, elements)) if node == container && *known == selector => Some(elements.clone()),
            _ => None,
        });
        cached.unwrap_or_else(|| {
            let elements = focusable_elements(container, selector);
            self.cache.set(Some((container.clone(), selector, elements.clone())));
            elements
        })
    }

    fn last_within(self, focusable: &[HtmlElement]) -> Option<usize> {
        self.last_focused.get().filter(|last| *last < focusable.len())
    }

    fn key_down(self, node: &HtmlElement, event: &web::KeyboardEvent) {
        let active = dom::document().active_element();
        if active.as_ref().and_then(|active| active.dyn_ref::<HtmlElement>()).is_some_and(is_text_entry) {
            return;
        }
        let RovingFocus { focusable_selector, enabled, .. } = self.latest.get();
        let key = event.key();
        if !enabled || !matches!(key.as_str(), "Home" | "End" | "ArrowUp" | "ArrowDown") {
            return;
        }
        let focusable = self.focusable(node);
        let count = focusable.len();
        if count == 0 {
            return;
        }
        let current = active
            .and_then(|active| closest_place(&focusable, &active, focusable_selector))
            .or_else(|| self.last_within(&focusable));
        let next = match (key.as_str(), current) {
            ("Home", _) | ("ArrowDown", None) => 0,
            ("End", _) | (_, None) => count - 1,
            ("ArrowDown", Some(current)) => (current + 1) % count,
            (_, Some(current)) => (current + count - 1) % count,
        };
        // With a single row the source still takes the arrow keys, as it compares before it wraps around.
        if Some(next) == current && matches!(key.as_str(), "Home" | "End") {
            return;
        }
        event.prevent_default();
        if !matches!(key.as_str(), "Home" | "End") {
            event.stop_propagation();
        }
        self.last_focused.set(Some(next));
        let _ = focusable[next].focus();
    }

    fn focus_in(self, node: &HtmlElement, event: &web::FocusEvent) {
        let Some(target) = event.target().and_then(|target| target.dyn_into::<HtmlElement>().ok()) else { return };
        let focusable = self.focusable(node);
        if let Some(next) = closest_place(&focusable, &target, self.latest.get().focusable_selector) {
            self.last_focused.set(Some(next));
            apply_tab_indices(&focusable, next);
        }
    }

    fn window_focused(self, node: &HtmlElement) {
        let focusable = self.focusable(node);
        let active = dom::document().active_element();
        if active.is_some_and(|active| node.contains(Some(&active))) {
            return;
        }
        if let Some(last) = self.last_within(&focusable) {
            let _ = focusable[last].focus();
        }
    }

    fn apply(self, node: &HtmlElement) {
        let focusable = self.focusable(node);
        let active = dom::document().active_element().filter(|active| node.contains(Some(active)));
        let active = active
            .and_then(|active| closest_place(&focusable, &active, self.latest.get().focusable_selector))
            .or_else(|| focusable.iter().position(is_selected_element))
            .or_else(|| self.last_within(&focusable));
        apply_tab_indices(&focusable, active.unwrap_or(0));
    }

    fn matters(self, record: &web::MutationRecord) -> bool {
        let selector = self.latest.get().focusable_selector;
        if record.type_() == "childList" {
            return has_focusable_node(&record.added_nodes(), selector) || has_focusable_node(&record.removed_nodes(), selector);
        }
        match record.attribute_name().as_deref() {
            Some("tabindex") => record
                .target()
                .is_some_and(|target| target.unchecked_ref::<Element>().has_attribute(ROVING_MANAGED_ATTR)),
            Some("disabled" | "aria-disabled" | "aria-current") => true,
            _ => false,
        }
    }
}

/// The arrow keys, Home and End move the focus through a list, which Tab enters at one place.
/// The answer is for `ref={}` of the list.
pub fn use_roving_focus_list(options: RovingFocus) -> Callback<Option<Element>> {
    let RovingFocus { focusable_selector, restore_focus_on_window_focus, enabled } = options;
    let node = use_state(|| None::<HtmlElement>);
    let roving =
        Roving { latest: use_ref(|| options), last_focused: use_ref(|| None), cache: use_ref(|| None) };
    let list = node.get();
    use_effect((enabled, focusable_selector), move || {
        roving.latest.set(options);
        roving.cache.set(None);
    });
    use_effect(
        (list.clone(), enabled),
        with!((list) move || {
            let node = list.filter(|_| enabled)?;
            let key_down = with!((node) move |event: web::KeyboardEvent| roving.key_down(&node, &event));
            let focus_in = with!((node) move |event: web::FocusEvent| roving.focus_in(&node, &event));
            Some((Listener::new(&node, "keydown", key_down), Listener::new(&node, "focusin", focus_in)))
        }),
    );
    use_effect(
        (list.clone(), restore_focus_on_window_focus, enabled),
        with!((list) move || {
            let node = list.filter(|_| restore_focus_on_window_focus && enabled)?;
            Some(Listener::new(&dom::window(), "focus", move |_: web::Event| roving.window_focused(&node)))
        }),
    );
    let scheduled = use_ref(|| None::<Frame>);
    use_effect(list.clone(), move || {
        let node = list?;
        roving.apply(&node);
        let options = web::MutationObserverInit::new();
        options.set_child_list(true);
        options.set_subtree(true);
        options.set_attributes(true);
        let names = ["tabindex", "disabled", "aria-disabled", "aria-current"];
        options.set_attribute_filter(&names.iter().map(|name| JsValue::from_str(name)).collect::<js_sys::Array>());
        let changed = with!((node) move |records: Vec<web::MutationRecord>| {
            if !records.iter().any(|record| roving.matters(record)) {
                return;
            }
            roving.cache.set(None);
            if scheduled.with(Option::is_none) {
                scheduled.set(Some(Frame::next(with!((node) move |_| {
                    scheduled.set(None);
                    roving.apply(&node);
                }))));
            }
        });
        let watch = MutationWatch::new(&node, &options, changed);
        Some((watch, move || {
            scheduled.set(None);
            roving.cache.set(None);
        }))
    });
    use_callback((), move |element: Option<Element>| node.set(element.map(JsCast::unchecked_into)))
}
