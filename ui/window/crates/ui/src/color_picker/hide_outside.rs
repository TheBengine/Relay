// SPDX-License-Identifier: AGPL-3.0-or-later
// After ariaHideOutside of react-aria, with `shouldUseInert`

use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use view::web::{Element, MutationObserverInit, Node as DomNode};
use view::MutationWatch;

fn is_announcer(element: &Element) -> bool {
    element.get_attribute("data-live-announcer").is_some_and(|value| value == "true")
}

/// Makes everything in `element` inert that neither is nor holds `keep`.
fn hide_in(element: &Element, keep: &Element, hidden: &RefCell<Vec<HtmlElement>>) {
    if element == keep || is_announcer(element) {
        return;
    }
    let holds_announcer = element.query_selector("[data-live-announcer]").ok().flatten().is_some();
    // What something else made inert is not counted as hidden, so the walk goes on inside it.
    let is_inert = element.dyn_ref::<HtmlElement>().is_some_and(HtmlElement::inert);
    if element.contains(Some(keep)) || holds_announcer || is_inert {
        let children = element.children();
        (0..children.length()).filter_map(|n| children.item(n)).for_each(|child| hide_in(&child, keep, hidden));
    } else if let Some(element) = element.dyn_ref::<HtmlElement>() {
        element.set_inert(true);
        hidden.borrow_mut().push(element.clone());
    }
}

/// Only `keep` can be used until what it answers is called; that goes for what comes later too.
pub(super) fn hide_outside(keep: Element) -> impl FnOnce() {
    let body: Element = dom::body().into();
    let hidden = Rc::new(RefCell::new(Vec::<HtmlElement>::new()));
    hide_in(&body, &keep, &hidden);
    let options = MutationObserverInit::new();
    options.set_child_list(true);
    options.set_subtree(true);
    let watch = MutationWatch::new(&body, &options, with!((hidden) move |changes| {
        for change in changes {
            let within = change.target();
            let is_known = |element: &DomNode| element.contains(within.as_ref());
            if is_known(&keep) || hidden.borrow().iter().any(|element| is_known(element)) {
                continue;
            }
            let added = change.added_nodes();
            let added = (0..added.length()).filter_map(|n| added.item(n)?.dyn_into::<Element>().ok());
            added.filter(|element| element.is_connected()).for_each(|element| hide_in(&element, &keep, &hidden));
        }
    }));
    move || {
        drop(watch);
        hidden.borrow().iter().for_each(|element| element.set_inert(false));
    }
}
