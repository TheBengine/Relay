// SPDX-License-Identifier: AGPL-3.0-or-later
// After FloatingFocusManager of @floating-ui/react. The source uses it only with `modal`, `order: ['content']`
// and without FloatingTree, so the ways without them are left out.

use super::elements::*;
use super::interactions::{floating_focus_element, OpenChange, Reason, FOCUS_GUARD};
use super::mark_others::mark_others;
use super::portal::{PORTAL, PORTAL_CONTEXT};
use super::tabbable::*;
use super::Floating;
use crate::utils::later;
use std::cell::RefCell;
use view::prelude::*;
use view::web::{Element, FocusOptions};

/// What gets the focus when it opens.
#[derive(Clone, PartialEq)]
pub enum InitialFocus {
    /// The first, second... that Tab stops at.
    Tabbable(usize),
    To(ElementRef),
    /// Nothing: whoever shows it takes care of that.
    Nothing,
}
impl<T: JsCast + Clone + 'static> From<Ref<Option<T>>> for InitialFocus {
    fn from(to: Ref<Option<T>>) -> Self {
        InitialFocus::To(to.into())
    }
}

/// What gets the focus back when it closes.
#[derive(Clone, PartialEq)]
pub enum ReturnFocus {
    Nothing,
    /// The reference, or what had it before.
    Before,
    To(ElementRef),
}
impl From<bool> for ReturnFocus {
    fn from(returns: bool) -> Self {
        if returns { ReturnFocus::Before } else { ReturnFocus::Nothing }
    }
}
impl<T: JsCast + Clone + 'static> From<Ref<Option<T>>> for ReturnFocus {
    fn from(to: Ref<Option<T>>) -> Self {
        ReturnFocus::To(to.into())
    }
}

thread_local! {
    static BEFORE: RefCell<Vec<Element>> = const { RefCell::new(Vec::new()) };
    static NEXT: RefCell<Option<Frame>> = const { RefCell::new(None) };
}

fn forget_disconnected() {
    BEFORE.with_borrow_mut(|before| before.retain(|element| element.is_connected()));
}
fn remember_focused(element: Option<&Element>) {
    forget_disconnected();
    if let Some(element) = element.filter(|element| !is_named(element, &["body"])) {
        BEFORE.with_borrow_mut(|before| {
            before.push(element.clone());
            if before.len() > 20 {
                before.remove(0);
            }
        });
    }
}

fn focus(element: &Element, prevent_scroll: bool) {
    let options = FocusOptions::new();
    options.set_prevent_scroll(prevent_scroll);
    let _ = element.unchecked_ref::<HtmlElement>().focus_with_options(&options);
}
/// In the next frame; only the last one asked for counts.
fn enqueue_focus(element: Option<Element>, prevent_scroll: bool) {
    later(NEXT.replace(Some(Frame::next(move |_| {
        if let Some(element) = &element {
            focus(element, prevent_scroll);
        }
    }))));
}

/// A dialog without anything to stop at is itself what Tab stops at.
fn handle_tab_index(element: &Element) {
    if !element.get_attribute("role").is_some_and(|role| role.contains("dialog")) {
        return;
    }
    let is_empty = !focusable(element).iter().any(|inside| {
        is_tabbable(inside) || inside.get_attribute("data-tabindex").is_some_and(|index| !index.starts_with('-'))
    });
    let index = element.get_attribute("tabindex");
    if is_empty {
        if index.as_deref() != Some("0") {
            let _ = element.set_attribute("tabindex", "0");
        }
    } else if index.as_deref() != Some("-1") || element.get_attribute("data-tabindex").is_some_and(|index| index != "-1") {
        let _ = element.set_attribute("tabindex", "-1");
        let _ = element.set_attribute("data-tabindex", "-1");
    }
}

pub(super) fn hidden_style() -> Style {
    style! {
        "border" => "0", "clip" => "rect(0 0 0 0)", "height" => "1px", "margin" => "-1px", "overflow" => "hidden", "padding" => "0",
        "position" => "fixed", "white-space" => "nowrap", "width" => "1px", "top" => "0", "left" => "0",
    }
}

/// Keeps the focus inside of its child, a thing placed with [`super::use_floating`], and hides the rest from screen
/// readers: `<FloatingFocusManager context={&floating}><div ref={floating.set_floating}>...</div></FloatingFocusManager>`.
#[component]
pub fn FloatingFocusManager(
    context: Floating,
    disabled: bool,
    #[default(InitialFocus::Tabbable(0))] initial_focus: InitialFocus,
    #[default(ReturnFocus::Before)] return_focus: ReturnFocus,
    /// Buttons at both ends for screen readers that close it.
    visually_hidden_dismiss: bool,
    /// The rest of the page cannot be clicked either.
    outside_elements_inert: bool,
    /// What else belongs to it and is not hidden.
    get_inside_elements: Option<Callback<(), Vec<Element>>>,
    children: Node,
) -> Node {
    let floating = context.elements.floating.clone();
    let reference = context.elements.dom_reference.clone();
    let content = floating_focus_element(floating.as_ref());
    let portal = use_context(&PORTAL_CONTEXT);
    let (open, shared) = (context.open, context.shared);
    let inside = use_ref(|| None);
    let returns = use_ref(|| return_focus.clone());
    let first = use_ref(|| initial_focus.clone());
    let prevent_return = use_ref(|| false);
    let guards = [use_ref(|| None::<Element>), use_ref(|| None::<Element>)];
    let dismiss = [use_ref(|| None::<Element>), use_ref(|| None::<Element>)];
    let ignores_initial = initial_focus == InitialFocus::Nothing;
    use_layout_effect(Always, move || {
        inside.set(get_inside_elements);
        returns.set(return_focus);
        first.set(initial_focus);
    });

    use_effect((disabled, content.clone()), with!((content) move || {
        let document = content.as_deref().map_or_else(dom::document, document_of);
        (!disabled).then(|| Listener::new(&document, "keydown", move |event: web::KeyboardEvent| {
            let Some(content) = content.as_ref().filter(|_| event.key() == "Tab") else { return };
            let active = document_of(content).active_element();
            // The guards have nothing to give the focus to.
            if contains(Some(content), active.as_deref()) && tabbable(content).is_empty() {
                event.prevent_default();
                event.stop_propagation();
            }
        }))
    }));

    let deps = (disabled, reference.clone(), floating.clone(), content.clone(), portal.is_some());
    use_effect(deps, with!((reference, floating, content, portal) move || {
        let mut listeners = Vec::new();
        let (Some(reference), Some(floating), false) = (reference, floating, disabled) else { return listeners };
        let left = move |on_reference: bool| {
            let content = content.clone();
            move |_: web::FocusEvent| {
                let content = content.clone();
                view::queue_microtask(move || {
                    if let Some(content) = content.filter(|_| on_reference) {
                        handle_tab_index(&content);
                    }
                    shared.update(|shared| shared.inside_react_tree = false);
                });
            }
        };
        listeners.push(Listener::new(&reference, "focusout", left(true)));
        listeners.push(Listener::new(&floating, "focusout", left(false)));
        if portal.is_some() {
            let timer = RefCell::new(None);
            listeners.push(Listener::with(&floating, "focusout", Listen::CAPTURE, move |_: web::Event| {
                shared.update(|shared| shared.inside_react_tree = true);
                let ends = Timer::after(0, move || shared.update(|shared| shared.inside_react_tree = false));
                later(timer.replace(Some(ends)));
            }));
        }
        listeners
    }));

    let deps = (disabled, floating.clone(), portal.clone(), outside_elements_inert);
    use_effect(deps, with!((floating, portal) move || {
        let floating = floating.filter(|_| !disabled)?;
        let around = portal.and_then(|portal| portal.node);
        let mut keep = vec![floating];
        keep.extend(around.iter().flat_map(|node| listed(node.query_selector_all(&format!("[{PORTAL}]")))));
        keep.extend(inside.get().into_iter().flat_map(|inside: Callback<(), Vec<Element>>| inside.run()));
        keep.extend(dismiss.into_iter().chain(guards).filter_map(Ref::get));
        Some(mark_others(keep, outside_elements_inert))
    }));

    use_layout_effect((disabled, open, content.clone(), ignores_initial), with!((content) move || {
        let Some(content) = content.filter(|_| !disabled) else { return };
        let before = document_of(&content).active_element();
        view::queue_microtask(move || {
            let wanted = match first.get() {
                InitialFocus::Tabbable(index) => tabbable(&content).get(index).cloned(),
                InitialFocus::To(to) => to.get(),
                InitialFocus::Nothing => None,
            };
            let to = wanted.unwrap_or_else(|| content.clone());
            // `view` draws sooner than React: a popout that closes may give the focus back into this one only now.
            let now = document_of(&content).active_element();
            let is_inside = [&before, &now].into_iter().any(|active| contains(Some(&content), active.as_deref()));
            if !ignores_initial && open && !is_inside {
                let is_whole = to == content;
                enqueue_focus(Some(to), is_whole);
            }
        });
    }));

    let bus = context.bus.clone();
    let deps = (disabled, floating.clone(), content.clone(), reference.clone(), portal.is_some());
    use_layout_effect(deps, with!((reference, portal, content) move || {
        let content = content.filter(|_| !disabled)?;
        let document = document_of(&content);
        remember_focused(document.active_element().as_ref());
        let hearing = bus.on_change(move |change| {
            let left = change.event.as_ref().is_some_and(|event| event.type_() == "mouseleave");
            match change.reason {
                Reason::Hover | Reason::SafePolygon if left => prevent_return.set(true),
                Reason::OutsidePress => prevent_return.set(false),
                _ => {}
            }
        });
        // Where the reference was, should it be gone by then.
        let fallback = document.create_element("span").ok()?;
        let _ = fallback.set_attribute("tabindex", "-1");
        let _ = fallback.set_attribute("aria-hidden", "true");
        let css = fallback.unchecked_ref::<HtmlElement>().style();
        for name in ["border", "clip", "height", "margin", "overflow", "padding", "position", "white-space", "width", "top", "left"] {
            let _ = css.set_property(name, hidden_style().get(name).map_or("", |value| value.as_str()));
        }
        if let Some(reference) = reference.as_ref().filter(|_| portal.is_some()) {
            let _ = reference.insert_adjacent_element("afterend", &fallback);
        }
        Some(move || {
            drop(hearing);
            let active = document.active_element();
            let was_inside = contains(floating.as_ref(), active.as_deref());
            let to = match returns.get() {
                ReturnFocus::To(to) => to.get(),
                _ => reference
                    .or_else(|| {
                        forget_disconnected();
                        BEFORE.with_borrow(|before| before.last().cloned())
                    })
                    .filter(|element| element.is_connected()),
            };
            let to = to.unwrap_or_else(|| fallback.clone());
            view::queue_microtask(move || {
                let to = if is_tabbable(&to) { to } else { tabbable(&to).into_iter().next().unwrap_or(to) };
                let moved_on = active.as_ref() != Some(&to) && active.as_ref() != document.body().as_deref();
                let returns = returns.get() != ReturnFocus::Nothing && !prevent_return.get();
                if returns && as_html(&to).is_some() && (!moved_on || was_inside) {
                    focus(&to, true);
                }
                fallback.remove();
            });
        })
    }));
    use_effect(disabled, move || {
        view::queue_microtask(move || prevent_return.set(false));
        || view::queue_microtask(forget_disconnected)
    });
    use_layout_effect((disabled, portal.clone(), open), move || {
        let manager = portal.filter(|_| !disabled)?.manager;
        manager.set(Some(open));
        Some(move || manager.set(None))
    });
    use_layout_effect((disabled, content.clone()), with!((content) move || {
        if let Some(content) = content.filter(|_| !disabled) {
            handle_tab_index(&content);
        }
    }));

    let guard = |at: usize| {
        let content = content.clone();
        let goes_to = move || {
            let all = content.as_ref().map(tabbable).unwrap_or_default();
            enqueue_focus(if at == 0 { all.last().cloned() } else { all.first().cloned() }, false);
        };
        jsx! {
            <span data-type="inside" ref={guards[at]} tabIndex={0} aria-hidden="true" {..Attrs::new().set(FOCUS_GUARD, "")}
                style={hidden_style()} onFocus={goes_to} />
        }
    };
    let hidden_dismiss = |at: usize| {
        let change = context.change.clone();
        (!disabled && visually_hidden_dismiss).then(|| jsx! {
            <button type="button" ref={dismiss[at]} tabIndex={-1} style={hidden_style()}
                onClick={move |e: MouseEvent| {
                    let event = Some(e.native().clone().into());
                    change.call(OpenChange { open: false, event, reason: Reason::HiddenDismiss })
                }}>"Dismiss"</button>
        })
    };
    jsx! {
        <>
            {(!disabled).then(|| guard(0))}
            {hidden_dismiss(0)}
            {children}
            {hidden_dismiss(1)}
            {(!disabled).then(|| guard(1))}
        </>
    }
}
