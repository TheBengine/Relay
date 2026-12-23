// SPDX-License-Identifier: AGPL-3.0-or-later
// After @base-ui/react/floating-ui-react/utils/{tabbable,enqueueFocus}

use std::cell::RefCell;
use view::prelude::*;

const CANDIDATES: &str = "a[href],button,input,select,textarea,summary,details,iframe,object,embed,[tabindex],[contenteditable]:not([contenteditable=\"false\"]),audio[controls],video[controls]";

/// Whether `later` stands after `earlier` on the page.
pub fn follows(earlier: &web::Node, later: &web::Node) -> bool {
    earlier.compare_document_position(later) & web::Node::DOCUMENT_POSITION_FOLLOWING != 0
}

pub fn active_element() -> Option<HtmlElement> {
    dom::document().active_element()?.dyn_into().ok()
}
/// Whether the focus is somewhere in `container`.
pub fn is_in(container: &HtmlElement) -> bool {
    active_element().is_some_and(|active| container.contains(Some(&active)))
}

pub fn is_visible(element: &web::Element) -> bool {
    let hidden = || {
        let style = dom::window().get_computed_style(element).ok()??;
        let visibility = style.get_property_value("visibility").ok()?;
        Some(matches!(visibility.as_str(), "hidden" | "collapse"))
    };
    element.is_connected() && element.get_client_rects().length() > 0 && hidden() == Some(false)
}

fn can_have_focus(element: &web::Element) -> bool {
    !matches!(element.matches(":disabled, input[type=\"hidden\"]"), Ok(true))
        && !matches!(element.closest("[inert], [hidden]"), Ok(Some(_)))
        && is_visible(element)
}

pub fn tabbable(container: &web::Element) -> Vec<HtmlElement> {
    let Ok(found) = container.query_selector_all(CANDIDATES) else { return Vec::new() };
    (0..found.length())
        .filter_map(|n| found.get(n)?.dyn_into::<HtmlElement>().ok())
        .filter(|element| element.tab_index() >= 0 && can_have_focus(element))
        .collect()
}

/// What Tab (`1`) or Shift+Tab (`-1`) would reach from here, else `fallback`.
pub fn focus_next_tabbable(direction: isize, fallback: Option<HtmlElement>) {
    let list = tabbable(&dom::body());
    let active = active_element();
    let at = list.iter().position(|element| Some(element) == active.as_ref());
    let next = match at {
        Some(at) => at.checked_add_signed(direction),
        None if direction > 0 => Some(0),
        None => list.len().checked_sub(1),
    };
    if let Some(element) = next.and_then(|next| list.get(next).cloned()).or(fallback) {
        let _ = element.focus();
    }
}

/// Things to focus with Tab are out of reach while the focus is outside of a menu beside which one is open.
pub fn disable_inside(container: &web::Element) {
    for element in tabbable(container) {
        let _ = element.set_attribute("data-tabindex", &element.get_attribute("tabindex").unwrap_or_default());
        let _ = element.set_attribute("tabindex", "-1");
    }
}
pub fn enable_inside(container: &web::Element) {
    let Ok(found) = container.query_selector_all("[data-tabindex]") else { return };
    for element in (0..found.length()).filter_map(|n| found.get(n)?.dyn_into::<web::Element>().ok()) {
        let kept = element.get_attribute("data-tabindex").unwrap_or_default();
        let _ = element.remove_attribute("data-tabindex");
        let _ = if kept.is_empty() { element.remove_attribute("tabindex") } else { element.set_attribute("tabindex", &kept) };
    }
}

pub fn focus_quietly(element: &HtmlElement) {
    let options = web::FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = element.focus_with_options(&options);
}

thread_local! {
    /// Only the last wish counts, whichever menu had it.
    static WAITING: RefCell<Option<Frame>> = const { RefCell::new(None) };
    static BEFORE: RefCell<Vec<HtmlElement>> = const { RefCell::new(Vec::new()) };
}

pub fn cancel_waiting() {
    WAITING.take();
}

/// Moves the focus now or with the next frame.
pub fn enqueue(element: Option<HtmlElement>, now: bool, scrolls: bool) {
    cancel_waiting();
    let Some(element) = element else { return };
    let run = move || {
        if scrolls {
            let _ = element.focus();
        } else {
            focus_quietly(&element);
        }
    };
    if now {
        run();
    } else {
        WAITING.set(Some(Frame::next(move |_| run())));
    }
}

/// What had the focus before menus opened, the last one at the end.
pub fn remember(element: Option<HtmlElement>) {
    BEFORE.with_borrow_mut(|before| {
        before.retain(|element| element.is_connected());
        if let Some(element) = element.filter(|element| *element != dom::body()) {
            before.push(element);
            if before.len() > 20 {
                before.remove(0);
            }
        }
    });
}
pub fn was_before(element: &web::Node) -> bool {
    remember(None);
    BEFORE.with_borrow(|before| before.last().is_some_and(|last| ***last == *element))
}
