// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useRovingFocusList.ts

use crate::utils::input_focus::is_text_entry;
use crate::utils::js::strings;
use std::rc::Rc;
use view::prelude::*;
use view::web::{Element, Event, NodeList};
use view::MutationWatch;

const ROVING_MANAGED_ATTR: &str = "data-roving-focus-managed";

fn is_disabled(element: &Element) -> bool {
    let own = js_sys::Reflect::get(element, &"disabled".into()).ok().and_then(|disabled| disabled.as_bool());
    own.unwrap_or_else(|| element.get_attribute("aria-disabled").as_deref() == Some("true"))
}

fn is_selected(element: &Element) -> bool {
    element.get_attribute("aria-current").as_deref() == Some("page")
        || element.get_attribute("aria-selected").as_deref() == Some("true")
}

fn elements_of(nodes: &NodeList) -> impl Iterator<Item = Element> + '_ {
    (0..nodes.length()).filter_map(|index| nodes.item(index)?.dyn_into().ok())
}

fn has_focusable(nodes: &NodeList, selector: &str) -> bool {
    elements_of(nodes).any(|element| {
        element.matches(selector).unwrap_or(false) || element.query_selector(selector).ok().flatten().is_some()
    })
}

fn apply_tab_indices(focusable: &[Element], active: usize) {
    let active = if active < focusable.len() { active } else { 0 };
    for (index, element) in focusable.iter().enumerate() {
        let wanted = if index == active { "0" } else { "-1" };
        if !element.has_attribute(ROVING_MANAGED_ATTR) {
            let _ = element.set_attribute(ROVING_MANAGED_ATTR, "");
        }
        if element.get_attribute("tabindex").as_deref() != Some(wanted) {
            let _ = element.set_attribute("tabindex", wanted);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RovingFocus {
    /// What the arrow keys go through, such as `[data-dm-item]`.
    pub focusable_selector: Str,
    pub restore_focus_on_window_focus: bool,
    pub enabled: bool,
}
impl RovingFocus {
    pub fn new(focusable_selector: impl Into<Str>) -> Self {
        Self { focusable_selector: focusable_selector.into(), restore_focus_on_window_focus: true, enabled: true }
    }
}

#[derive(Clone, Copy)]
struct Roving {
    options: Ref<RovingFocus>,
    last_index: Ref<Option<usize>>,
    cache: Ref<Option<(Element, Str, Rc<Vec<Element>>)>>,
    frame: Ref<Option<Frame>>,
}

impl Roving {
    fn focusable(self, node: &Element) -> Rc<Vec<Element>> {
        let selector = self.options.with(|options| options.focusable_selector.clone());
        let known = self.cache.with(|cache| {
            cache.as_ref().filter(|(of, by, _)| of == node && *by == selector).map(|(_, _, all)| all.clone())
        });
        known.unwrap_or_else(|| {
            let found = node.query_selector_all(&selector).ok();
            let all: Vec<_> = found.iter().flat_map(elements_of).filter(|element| !is_disabled(element)).collect();
            let all = Rc::new(all);
            self.cache.set(Some((node.clone(), selector, all.clone())));
            all
        })
    }

    /// The place of the item that `element` is or stands in.
    fn index_of(self, focusable: &[Element], element: Option<&Element>) -> Option<usize> {
        let selector = self.options.with(|options| options.focusable_selector.clone());
        let item = element?.closest(&selector).ok()??;
        focusable.iter().position(|known| *known == item)
    }

    fn key_down(self, node: &Element, event: &web::KeyboardEvent) {
        let active = dom::document().active_element();
        if active.as_ref().is_some_and(is_text_entry) || !self.options.with(|options| options.enabled) {
            return;
        }
        let key = event.key();
        if !matches!(key.as_str(), "Home" | "End" | "ArrowUp" | "ArrowDown") {
            return;
        }
        let focusable = self.focusable(node);
        let count = focusable.len();
        if count == 0 {
            return;
        }
        let current =
            self.index_of(&focusable, active.as_ref()).or_else(|| self.last_index.get().filter(|last| *last < count));
        let next = match (key.as_str(), current) {
            ("Home", _) | ("ArrowDown", None) => 0,
            ("End", _) | ("ArrowUp", None) => count - 1,
            ("ArrowDown", Some(current)) => (current + 1) % count,
            (_, Some(current)) => (current + count - 1) % count,
            _ => return,
        };
        // A single item is reached again and again with the arrows, but not with Home and End.
        if Some(next) == current && matches!(key.as_str(), "Home" | "End") {
            return;
        }
        let Some(target) = focusable.get(next) else { return };
        event.prevent_default();
        if key.starts_with("Arrow") {
            event.stop_propagation();
        }
        self.last_index.set(Some(next));
        let _ = target.unchecked_ref::<HtmlElement>().focus();
    }

    fn focus_in(self, node: &Element, event: &Event) {
        let target: Option<Element> = event.target().and_then(|target| target.dyn_into().ok());
        let focusable = self.focusable(node);
        if let Some(index) = self.index_of(&focusable, target.as_ref()) {
            self.last_index.set(Some(index));
            apply_tab_indices(&focusable, index);
        }
    }

    fn window_focused(self, node: &Element) {
        let focusable = self.focusable(node);
        if dom::document().active_element().is_some_and(|active| node.contains(Some(&active))) {
            return;
        }
        if let Some(target) = self.last_index.get().and_then(|last| focusable.get(last)) {
            let _ = target.unchecked_ref::<HtmlElement>().focus();
        }
    }

    fn apply(self, node: &Element) {
        let focusable = self.focusable(node);
        let active = dom::document().active_element().filter(|active| node.contains(Some(active)));
        let index = self
            .index_of(&focusable, active.as_ref())
            .or_else(|| focusable.iter().position(is_selected))
            .or_else(|| self.last_index.get().filter(|last| *last < focusable.len()))
            .unwrap_or(0);
        apply_tab_indices(&focusable, index);
    }

    fn changed(self, node: &Element, records: &[web::MutationRecord]) {
        let selector = self.options.with(|options| options.focusable_selector.clone());
        let matters = records.iter().any(|record| {
            if record.type_() == "childList" {
                return has_focusable(&record.added_nodes(), &selector) || has_focusable(&record.removed_nodes(), &selector);
            }
            let managed = || {
                let target: Option<Element> = record.target().and_then(|target| target.dyn_into().ok());
                target.is_some_and(|target| target.has_attribute(ROVING_MANAGED_ATTR))
            };
            record.attribute_name().is_some_and(|name| name != "tabindex" || managed())
        });
        if !matters {
            return;
        }
        self.cache.set(None);
        if self.frame.with(Option::is_none) {
            let node = node.clone();
            self.frame.set(Some(Frame::next(move |_| {
                self.frame.set(None);
                self.apply(&node);
            })));
        }
    }
}

/// One Tab stop for a whole list; arrow keys, Home and End go through it.
/// `let list = use_roving_focus_list(RovingFocus::new("[data-item]")); <div ref={list}>`
pub fn use_roving_focus_list(options: RovingFocus) -> Callback<Option<Element>> {
    let node = use_state(|| None::<Element>);
    let roving = Roving {
        options: use_ref(|| options.clone()),
        last_index: use_ref(|| None),
        cache: use_ref(|| None),
        frame: use_ref(|| None),
    };
    let (enabled, restore) = (options.enabled, options.restore_focus_on_window_focus);
    use_effect((enabled, options.focusable_selector.clone()), move || {
        roving.options.set(options);
        roving.cache.set(None);
    });
    use_effect((node.get(), enabled), move || {
        let node = node.get().filter(|_| enabled)?;
        let keys = Listener::new(&node, "keydown", with!((node) move |event: web::KeyboardEvent| {
            roving.key_down(&node, &event);
        }));
        let focus = Listener::new(&node.clone(), "focusin", move |event: Event| roving.focus_in(&node, &event));
        Some((keys, focus))
    });
    use_effect((node.get(), restore, enabled), move || {
        let node = node.get().filter(|_| restore && enabled)?;
        Some(Listener::new(&dom::window(), "focus", move |_: Event| roving.window_focused(&node)))
    });
    use_effect(node.get(), move || {
        let node = node.get()?;
        roving.apply(&node);
        let init = web::MutationObserverInit::new();
        init.set_child_list(true);
        init.set_subtree(true);
        init.set_attributes(true);
        init.set_attribute_filter(&strings(&["tabindex", "disabled", "aria-disabled", "aria-current"]));
        let watch = MutationWatch::new(&node.clone(), &init, move |records| roving.changed(&node, &records));
        Some(move || {
            drop(watch);
            roving.frame.set(None);
            roving.cache.set(None);
        })
    });
    use_callback((), move |element| node.set(element))
}
