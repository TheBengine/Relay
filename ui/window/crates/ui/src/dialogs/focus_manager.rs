// SPDX-License-Identifier: AGPL-3.0-or-later
// After FloatingFocusManager, FloatingOverlay and markOthers of @floating-ui/react

//! Keeps the keyboard inside of a window, and everything else out of reach meanwhile.

use std::cell::{Cell, RefCell};
use ui_base::accessibility::tabbable_elements;
use view::prelude::*;
use view::web::{Element, FocusOptions};

const INERT: &str = "inert";
const MARK: &str = "data-floating-ui-inert";
const SCROLLBAR_WIDTH: &str = "--floating-ui-scrollbar-width";

struct Marked {
    element: Element,
    count: u32,
    was_inert: bool,
}
thread_local! {
    static MARKED: RefCell<Vec<Marked>> = const { RefCell::new(Vec::new()) };
    static SCROLL_LOCKS: Cell<u32> = const { Cell::new(0) };
}

fn all(list: Result<web::NodeList, JsValue>) -> Vec<Element> {
    let Ok(list) = list else { return Vec::new() };
    (0..list.length()).filter_map(|at| list.item(at)).map(JsCast::unchecked_into).collect()
}

/// Makes everything inert that neither holds one of `avoid` nor stands in it. Undone when the answer runs.
fn mark_others(avoid: Vec<Element>, body: &HtmlElement) -> impl FnOnce() {
    let mut found = Vec::new();
    let mut open: Vec<Element> = vec![body.clone().into()];
    while let Some(parent) = open.pop() {
        if avoid.contains(&parent) {
            continue;
        }
        let children = parent.children();
        for child in (0..children.length()).filter_map(|at| children.item(at)) {
            if avoid.iter().any(|kept| child.contains(Some(kept))) {
                open.push(child);
            } else if child.tag_name() != "SCRIPT" {
                found.push(child);
            }
        }
    }
    for element in &found {
        MARKED.with_borrow_mut(|marked| match marked.iter_mut().find(|known| known.element == *element) {
            Some(known) => known.count += 1,
            None => {
                let was_inert = element.has_attribute(INERT);
                let _ = element.set_attribute(INERT, "");
                let _ = element.set_attribute(MARK, "");
                marked.push(Marked { element: element.clone(), count: 1, was_inert });
            }
        });
    }
    move || {
        MARKED.with_borrow_mut(|marked| {
            for element in &found {
                let Some(at) = marked.iter().position(|known| known.element == *element) else { continue };
                marked[at].count -= 1;
                if marked[at].count == 0 {
                    let known = marked.swap_remove(at);
                    let _ = known.element.remove_attribute(MARK);
                    if !known.was_inert {
                        let _ = known.element.remove_attribute(INERT);
                    }
                }
            }
        });
    }
}

fn hidden_style() -> Style {
    style! {
        "border" => 0, "clip" => "rect(0px, 0px, 0px, 0px)", "height" => "1px", "margin" => "-1px", "overflow" => "hidden",
        "padding" => 0, "position" => "fixed", "white-space" => "nowrap", "width" => "1px", "top" => 0, "left" => 0,
    }
}

#[component]
fn FocusGuard(on_focus: Callback) -> Node {
    jsx! {
        <span onFocus={move || on_focus.run()} data-type="inside" tabIndex={0} aria-hidden="true" data-floating-ui-focus-guard="" style={hidden_style()} />
    }
}

fn focus(element: &HtmlElement) {
    let options = FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = element.focus_with_options(&options);
}

/// Around the only child, which is `floating`.
#[component]
pub fn FocusManager(
    children: Node,
    floating: Ref<Option<HtmlElement>>,
    /// What gets the focus first; else the first thing Tab stops at.
    initial_focus: Option<ElementRef>,
    disabled: bool,
    /// Buttons nobody sees, for screen readers.
    visually_hidden_dismiss: bool,
    /// Stay usable although they stand outside.
    inside_elements: Callback<(), Vec<Element>>,
) -> Node {
    let first_tabbable = move |last: bool| {
        let Some(floating) = floating.get() else { return };
        let mut found = tabbable_elements(&floating);
        let edge = if last { found.pop() } else { (!found.is_empty()).then(|| found.remove(0)) };
        focus(&edge.unwrap_or(floating));
    };
    use_layout_effect((disabled, initial_focus.clone()), move || {
        let floating = floating.get().filter(|_| !disabled)?;
        // One frame later, so that something else can take the focus first.
        Some(Frame::next(move |_| {
            let active = floating.owner_document().and_then(|document| document.active_element());
            if active.is_some_and(|active| floating.contains(Some(&active))) {
                return;
            }
            match initial_focus.and_then(|wanted| wanted.get()) {
                Some(wanted) => focus(wanted.unchecked_ref()),
                None => first_tabbable(false),
            }
        }))
    });
    use_effect((disabled, floating.get()), move || {
        let floating = floating.get().filter(|_| !disabled)?;
        let document = floating.owner_document()?;
        let body = document.body()?;
        let mut avoid = inside_elements.run();
        avoid.extend(all(body.query_selector_all("[aria-live],[role=\"status\"],output")));
        avoid.push(floating.into());
        Some(mark_others(avoid, &body))
    });
    // A window with nothing to stop at keeps the focus itself.
    use_effect(disabled, move || {
        let node = floating.get().filter(|_| !disabled)?;
        Some(Listener::new(&node.clone(), "keydown", move |event: web::KeyboardEvent| {
            if event.key() == "Tab" && tabbable_elements(&node).is_empty() {
                event.prevent_default();
                event.stop_propagation();
            }
        }))
    });
    if disabled {
        return jsx! { <>{Node::Empty}{Node::Empty}{children}{Node::Empty}{Node::Empty}</> };
    }
    let dismiss = || visually_hidden_dismiss.then(|| jsx! { <button type="button" tabIndex={-1} style={hidden_style()}>"Dismiss"</button> });
    jsx! {
        <>
            <FocusGuard onFocus={move || first_tabbable(true)} />
            {dismiss()}
            {children}
            {dismiss()}
            <FocusGuard onFocus={move || first_tabbable(false)} />
        </>
    }
}

fn lock_scroll() -> impl FnOnce() {
    let body = dom::body();
    let style = body.style();
    SCROLL_LOCKS.set(SCROLL_LOCKS.get() + 1);
    if SCROLL_LOCKS.get() == 1 {
        let inner = dom::window().inner_width().ok().and_then(|width| width.as_f64()).unwrap_or(0.0);
        let client = dom::document().document_element().map_or(inner, |root| f64::from(root.client_width()));
        let _ = style.set_property("overflow", "hidden");
        let _ = style.set_property(SCROLLBAR_WIDTH, &format!("{}px", inner - client));
    }
    move || {
        SCROLL_LOCKS.set(SCROLL_LOCKS.get() - 1);
        if SCROLL_LOCKS.get() == 0 {
            let _ = style.remove_property("overflow");
            let _ = style.remove_property(SCROLLBAR_WIDTH);
        }
    }
}

/// Fills the window; with `lock_scroll` the page behind does not scroll meanwhile.
#[component]
pub fn Overlay(lock_scroll: bool, style: Style, children: Node, #[rest] rest: Attrs) -> Node {
    use_layout_effect(lock_scroll, move || lock_scroll.then(self::lock_scroll));
    let place = style! { "position" => "fixed", "overflow" => "auto", "inset" => 0 };
    jsx! { <div style={place.merge(style)} {..rest}>{children}</div> }
}
