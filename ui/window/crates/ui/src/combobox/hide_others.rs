// SPDX-License-Identifier: AGPL-3.0-or-later
// After markOthers of @base-ui/react: hides the rest of the page from screen readers, and marks it

use std::cell::RefCell;
use view::web::Element;

const MARKER: &str = "data-base-ui-inert";

struct Count {
    element: Element,
    attribute: &'static str,
    times: u32,
    /// It was hidden before and stays so.
    is_own: bool,
}
thread_local! {
    static COUNTS: RefCell<Vec<Count>> = const { RefCell::new(Vec::new()) };
}

fn add(element: &Element, attribute: &'static str) {
    COUNTS.with_borrow_mut(|counts| {
        if let Some(known) = counts.iter_mut().find(|count| count.element == *element && count.attribute == attribute) {
            known.times += 1;
            return;
        }
        let is_own = attribute != MARKER && element.get_attribute(attribute).is_some_and(|value| value != "false");
        if !is_own {
            let _ = element.set_attribute(attribute, if attribute == MARKER { "" } else { "true" });
        }
        counts.push(Count { element: element.clone(), attribute, times: 1, is_own });
    });
}

fn take_off(element: &Element, attribute: &'static str) {
    COUNTS.with_borrow_mut(|counts| {
        let Some(at) = counts.iter().position(|count| count.element == *element && count.attribute == attribute) else { return };
        if let Some(count) = counts.get_mut(at) {
            count.times -= 1;
            if count.times > 0 {
                return;
            }
        }
        if !counts.swap_remove(at).is_own {
            let _ = element.remove_attribute(attribute);
        }
    });
}

fn outside_of(parent: &Element, keep: &[Element], outside: &mut Vec<Element>) {
    if keep.contains(parent) {
        return;
    }
    let children = parent.children();
    for child in (0..children.length()).filter_map(|n| children.item(n)) {
        if child.local_name() == "script" {
            continue;
        } else if keep.iter().any(|element| child.contains(Some(element))) {
            outside_of(&child, keep, outside);
        } else {
            outside.push(child);
        }
    }
}

/// Everything except `marked_around` is marked, everything except `keep` and what announces things is hidden,
/// until what it answers is called. Without `keep` nothing is hidden.
pub(super) fn hide_others(marked_around: &Element, keep: Option<Vec<Element>>) -> impl FnOnce() + 'static {
    let body = marked_around.owner_document().and_then(|document| document.body());
    let (mut marked, mut hidden) = (Vec::new(), Vec::new());
    if let Some(body) = &body {
        if let Some(mut keep) = keep {
            if let Ok(live) = body.query_selector_all("[aria-live]") {
                keep.extend((0..live.length()).filter_map(|n| live.item(n)).map(view::wasm_bindgen::JsCast::unchecked_into));
            }
            outside_of(body, &keep, &mut hidden);
        }
        outside_of(body, std::slice::from_ref(marked_around), &mut marked);
    }
    hidden.iter().for_each(|element| add(element, "aria-hidden"));
    marked.iter().for_each(|element| add(element, MARKER));
    move || {
        marked.iter().for_each(|element| take_off(element, MARKER));
        hidden.iter().for_each(|element| take_off(element, "aria-hidden"));
    }
}
