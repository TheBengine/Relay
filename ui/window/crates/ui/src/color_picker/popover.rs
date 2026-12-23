// SPDX-License-Identifier: AGPL-3.0-or-later
// After Popover and Dialog of react-aria-components: Overlay, FocusScope, usePopover and what they stand on

use super::hide_outside::hide_outside;
use super::interactions::focus_without_scrolling;
use super::placing::{place, Placed};
use std::cell::Cell;
use std::rc::Rc;
use ui_base::utils::later;
use view::prelude::*;
use view::web::{Element, KeyboardEvent as NativeKeyboardEvent};
use view::{Listen, Listener, ResizeWatch};

pub(super) fn visually_hidden() -> Style {
    style! {
        "border" => "0px", "clip" => "rect(0px, 0px, 0px, 0px)", "clip-path" => "inset(50%)", "height" => "1px",
        "margin" => "-1px", "overflow" => "hidden", "padding" => "0px", "position" => "absolute", "width" => "1px",
        "white-space" => "nowrap",
    }
}

fn contains(container: Ref<Option<Element>>, element: Option<&Element>) -> bool {
    element.is_some_and(|element| container.with(|container| container.as_ref().is_some_and(|c| c.contains(Some(element)))))
}

/// Runs when what moves on the element has come to rest.
fn when_still(element: Option<Element>, run: impl FnOnce() + 'static) {
    let moving = element.and_then(|element| {
        let find = js_sys::Reflect::get(&element, &"getAnimations".into()).ok()?;
        find.dyn_into::<js_sys::Function>().ok()?.call0(&element).ok()
    });
    let moving = moving.map(|list| js_sys::Array::from(&list)).unwrap_or_default();
    let ends: js_sys::Array = moving.iter().filter_map(|one| js_sys::Reflect::get(&one, &"finished".into()).ok()).collect();
    if ends.length() == 0 {
        run();
        return;
    }
    view::spawn(async move {
        let _ = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::all_settled(&ends)).await;
        view::flush_sync(run);
    });
}

/// What opens at a button, below its beginning. Stays until it has faded out.
#[component]
pub(super) fn Popover(
    is_open: bool,
    on_close: Callback<()>,
    trigger: Ref<Option<Element>>,
    labelled_by: Str,
    class_name: Str,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    let is_there = use_state(|| is_open);
    let popover = use_ref(|| None::<Element>);
    let newest = use_latest(move |()| is_open);
    use_layout_effect(is_open, move || {
        if is_open {
            is_there.set(true);
        } else if untracked(|| is_there.get()) {
            when_still(popover.get(), move || {
                if !newest.call(()) {
                    is_there.set(false);
                }
            });
        }
    });
    if !is_open && !is_there.get() {
        return Node::Empty;
    }
    let inner = jsx! {
        <PopoverInner isOpen={is_open} onClose={on_close} trigger={trigger} popover={popover} labelledBy={labelled_by}
            className={class_name} {..rest}
        >
            {children}
        </PopoverInner>
    };
    view::portal(inner, &dom::body())
}

#[component]
fn PopoverInner(
    is_open: bool,
    on_close: Callback<()>,
    trigger: Ref<Option<Element>>,
    popover: Ref<Option<Element>>,
    labelled_by: Str,
    class_name: Str,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    let container = use_ref(|| None::<Element>);
    let placed = use_state(|| None::<Placed>);
    let entering = use_state(|| true);
    let on_close = use_latest(move |()| on_close.call(()));

    let update = use_callback(is_open, move |()| {
        if let (true, Some(trigger), Some(popover)) = (is_open, trigger.get(), popover.get()) {
            placed.set(Some(place(&trigger, &popover)));
        }
    });
    use_layout_effect(is_open, move || {
        update.call(());
        let resized = Listener::new(&dom::window(), "resize", with!((update) move |_: web::Event| update.call(())));
        let watched: Vec<Element> = [trigger.get(), popover.get()].into_iter().flatten().collect();
        let sized = ResizeWatch::new(&watched.iter().collect::<Vec<_>>(), move |_| update.call(()));
        move || drop((resized, sized))
    });
    let is_placed = placed.with(Option::is_some);
    use_layout_effect(is_placed, move || {
        if is_placed {
            when_still(popover.get(), move || entering.set(false));
        }
    });
    use_layout_effect(is_open, move || is_open.then(prevent_scroll));
    use_effect(is_open, move || container.get().filter(|_| is_open).map(hide_outside));
    use_close_outside(container, is_open, on_close.clone());
    use_focus_scope(container, is_open);

    let on_key_down = with!((on_close) move |event: KeyboardEvent| {
        let held = event.ctrl_key() || event.alt_key() || event.shift_key() || event.meta_key();
        if event.key() == "Escape" && !held && !event.repeat() && !event.is_composing() {
            event.prevent_default();
            event.stop_propagation();
            on_close.call(());
        }
    });
    let state = placed.get();
    let style = match &state {
        None => style! { "position" => "fixed", "top" => "0px", "left" => "0px", "z-index" => "100000", "max-height" => "100vh" },
        Some(placed) => placed.style(),
    };
    jsx! {
        <>
            <span data-focus-scope-start="true" hidden />
            {is_open.then(|| jsx!(<div data-testid="underlay" style={style! { "position" => "fixed", "inset" => "0px" }} />))}
            <div ref={container} style={style! { "display" => "contents" }}>
                <div {..rest} ref={popover} className={class_name} style={style} dir="ltr" data-rac="" aria-labelledby={labelled_by}
                    data-trigger="DialogTrigger" data-placement={state.as_ref().map(Placed::side)}
                    data-entering={(is_placed && entering.get() && is_open).then_some("true")}
                    data-exiting={(!is_open).then_some("true")} onKeyDown={on_key_down}
                >
                    <DismissButton onDismiss={&on_close} />
                    {children}
                    <DismissButton onDismiss={&on_close} />
                </div>
            </div>
            <span data-focus-scope-end="true" hidden />
        </>
    }
}

/// For screen readers.
#[component]
fn DismissButton(on_dismiss: Callback<()>) -> Node {
    jsx! {
        <div style={visually_hidden()}>
            <button id={use_id()} aria-label="Dismiss" tabIndex={-1} style={style! { "width" => "1px", "height" => "1px" }}
                onClick={move || on_dismiss.call(())} />
        </div>
    }
}

fn prevent_scroll() -> impl FnOnce() {
    let page = dom::document().document_element().and_then(|page| page.dyn_into::<HtmlElement>().ok());
    let before = page.map(|page| {
        let has_bar = dom::window().inner_width().ok().and_then(|width| width.as_f64()) > Some(f64::from(page.client_width()));
        let set = [("scrollbar-gutter", "stable"), ("overflow", "hidden")].into_iter().skip(usize::from(!has_bar));
        let before: Vec<_> = set
            .map(|(name, value)| {
                let before = page.style().get_property_value(name).unwrap_or_default();
                let _ = page.style().set_property(name, value);
                (name, before)
            })
            .collect();
        (page, before)
    });
    move || {
        for (page, name, value) in before.iter().flat_map(|(page, all)| all.iter().map(move |(name, value)| (page, name, value))) {
            let _ = page.style().set_property(name, value);
        }
    }
}

/// A press that begins and ends outside closes, and does nothing else.
fn use_close_outside(container: Ref<Option<Element>>, is_open: bool, on_close: Callback<()>) {
    use_effect(is_open, move || {
        is_open.then(|| {
            let is_down = Rc::new(Cell::new(false));
            let is_outside = move |event: &web::PointerEvent| {
                let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
                event.button() <= 0 && target.is_none_or(|target| target.is_connected() && !contains(container, Some(&target)))
            };
            let down = Listener::with(&dom::document(), "pointerdown", Listen::CAPTURE, with!((is_down) move |event: web::PointerEvent| {
                if is_outside(&event) {
                    event.stop_propagation();
                    is_down.set(true);
                }
            }));
            let click = Listener::with(&dom::document(), "click", Listen::CAPTURE, move |event: web::PointerEvent| {
                if is_down.replace(false) && is_outside(&event) {
                    event.stop_propagation();
                    on_close.call(());
                }
            });
            move || later((down, click))
        })
    });
}

const TABBABLE: &str = "input:not([disabled]):not([type=hidden]),select:not([disabled]),textarea:not([disabled]),button:not([disabled]),a[href],[tabindex],audio[controls],video[controls],[contenteditable]:not([contenteditable=false])";

/// Tab goes round within, the focus does not leave, and in the end goes back to where it was.
fn use_focus_scope(container: Ref<Option<Element>>, is_open: bool) {
    let before = use_ref(|| dom::document().active_element());
    let last = use_ref(|| None::<Element>);
    use_effect(is_open, move || {
        is_open.then(|| {
            let document = dom::document();
            let keys = Listener::new(&document, "keydown", move |event: NativeKeyboardEvent| {
                let held = event.alt_key() || event.ctrl_key() || event.meta_key();
                let focused = dom::document().active_element();
                if event.key() != "Tab" || held || event.is_composing() || !contains(container, focused.as_ref()) {
                    return;
                }
                if let (Some(focused), Some(next)) = (focused, container.get()) {
                    event.prevent_default();
                    if let Some(next) = next_tabbable(&next, &focused, event.shift_key()) {
                        let _ = next.focus();
                    }
                }
            });
            let came = Listener::new(&document, "focusin", move |event: web::FocusEvent| {
                let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
                if contains(container, target.as_ref()) {
                    last.set(target);
                } else if let Some(last) = last.get() {
                    focus_without_scrolling(&last);
                }
            });
            let went = Listener::new(&document, "focusout", move |event: web::FocusEvent| {
                let from = event.target().and_then(|target| target.dyn_into::<Element>().ok());
                if !contains(container, from.as_ref()) || event.related_target().is_some() {
                    return;
                }
                view::next_frame(move || {
                    let is_lost = !contains(container, dom::document().active_element().as_ref());
                    if let Some(from) = from.filter(|from| is_lost && contains(container, Some(from))) {
                        focus_without_scrolling(&from);
                    }
                });
            });
            move || later([keys, came, went])
        })
    });
    use_layout_effect((), move || {
        move || {
            let Some(before) = before.get() else { return };
            view::next_frame(move || {
                let document = dom::document();
                let is_lost = document.active_element().is_none_or(|now| document.body().is_some_and(|body| *body == now));
                if is_lost && before.is_connected() {
                    focus_without_scrolling(&before);
                }
            });
        }
    });
}

fn next_tabbable(container: &Element, from: &Element, is_back: bool) -> Option<HtmlElement> {
    let found = container.query_selector_all(TABBABLE).ok()?;
    let all = (0..found.length()).filter_map(|n| found.item(n)?.dyn_into::<HtmlElement>().ok());
    let all: Vec<HtmlElement> = all.filter(|element| element.tab_index() >= 0).collect();
    let is_after = |element: &HtmlElement| from.compare_document_position(element) & web::Node::DOCUMENT_POSITION_FOLLOWING != 0;
    let is_before = |element: &HtmlElement| from.compare_document_position(element) & web::Node::DOCUMENT_POSITION_PRECEDING != 0;
    if is_back {
        all.iter().rev().find(|element| is_before(element)).or(all.last()).cloned()
    } else {
        all.iter().find(|element| is_after(element)).or(all.first()).cloned()
    }
}

/// The dialog in the popover. Takes the focus unless something in it has it.
#[component]
pub(super) fn Dialog(class_name: Option<Str>, children: Node, #[rest] rest: Attrs) -> Node {
    let section = use_ref(|| None::<Element>);
    use_effect((), move || {
        let has_focus = contains(section, dom::document().active_element().as_ref());
        if let Some(section) = section.get().filter(|_| !has_focus) {
            focus_without_scrolling(&section);
        }
    });
    jsx!(<section {..rest} ref={section} className={class_name} data-rac="" role="dialog" tabIndex={-1}>{children}</section>)
}
