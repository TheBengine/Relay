// SPDX-License-Identifier: AGPL-3.0-or-later
// After @base-ui/react/menu/{portal,backdrop,positioner,popup} and FloatingFocusManager

use super::focus::{self, focus_quietly, tabbable};
use super::outside_press::{close_on_outside_press, Inside};
use super::placing::{place, Avoid, Placed, Rect, Sides, Wish};
use super::state::{is_rtl, logical_side, MenuRef, ShownAt, MENU};
use super::{hover, keys, mark_others};
use std::rc::Rc;
use ui_base::floating::{Align, Placement};
use view::prelude::*;

/// A menu that is open for as long as it is there.
#[component]
pub fn Root(on_close: Callback, children: Node) -> Node {
    let (id, root_id) = (use_id(), use_id());
    let menu = use_memo((), move || MenuRef::new(None, &id, root_id));
    menu.on_close.replace(Some(on_close));
    MENU.provide(Some(menu), children)
}

fn node_of(target: Option<web::EventTarget>) -> Option<web::Node> {
    target.and_then(|target| target.dyn_into().ok())
}

/// Something to focus that cannot be seen: it tells when Tab leaves the menu.
#[component]
fn Guard(outside: bool, on_focus: Callback<Option<web::Node>>, at: Option<Ref<Option<HtmlElement>>>) -> Node {
    let style = style! {
        "clip-path" => "inset(50%)", "overflow" => "hidden", "white-space" => "nowrap", "border" => "0",
        "padding" => "0", "width" => "1px", "height" => "1px", "margin" => "0", "position" => "fixed",
        "top" => "0", "left" => "0",
    };
    jsx! {
        <span ref={at} tabIndex={0} aria-hidden="true" data-base-ui-focus-guard=""
            data-type={if outside { "outside" } else { "inside" }} style={style}
            onFocus={move |event: FocusEvent| on_focus.call(node_of(event.related_target()))} />
    }
}

/// Puts the menu at the end of `container`; a submenu without one goes where its parent is.
#[component]
pub fn Portal(container: Option<HtmlElement>, children: Node, #[rest] rest: Attrs) -> Node {
    let id = use_id();
    let node = use_ref(|| None::<HtmlElement>);
    let before = use_ref(|| None::<HtmlElement>);
    let after = use_ref(|| None::<HtmlElement>);
    let guards = use_memo((), || Guards { before: Ref::new(None), after: Ref::new(None), last: after });
    let Some(menu) = use_context(&MENU) else { return Node::default() };
    let open = menu.open.get();
    use_layout_effect(open, with!((menu) move || {
        menu.portal.replace(node.get());
        let portal = node.get().filter(|_| menu.parent.is_some())?;
        // What lies in a submenu is not reached with Tab from elsewhere.
        let listen = |kind: &'static str| {
            let inside = portal.clone();
            Listener::with(&portal, kind, Listen::CAPTURE, move |event: web::FocusEvent| {
                let other = node_of(event.related_target());
                if other.is_none() || inside.contains(other.as_ref()) {
                    return;
                }
                if event.type_() == "focusin" { focus::enable_inside(&inside) } else { focus::disable_inside(&inside) }
            })
        };
        Some((listen("focusin"), listen("focusout")))
    }));
    let inherited = || menu.parent.as_ref().and_then(|parent| parent.portal.borrow().clone());
    let Some(container) = container.or_else(inherited).filter(|_| open) else { return Node::default() };
    let content = GUARDS.provide(Some(guards), children);
    let content = portal(jsx! { <div ref={node} id={id.clone()} data-base-ui-portal="" {..rest}>{content}</div> }, &container);
    if menu.parent.is_none() {
        return content;
    }
    let came_from_menu = with!((menu) move |from: &Option<web::Node>| {
        from.is_some() && menu.portal.borrow().as_ref().is_some_and(|portal| portal.contains(from.as_ref()))
    });
    let to_before = with!((came_from_menu) move |from: Option<web::Node>| {
        if came_from_menu(&from) {
            focus::focus_next_tabbable(-1, None);
        } else if let Some(guard) = guards.before.get() {
            let _ = guard.focus();
        }
    });
    let to_after = with!((menu) move |from: Option<web::Node>| {
        if came_from_menu(&from) {
            focus::focus_next_tabbable(1, None);
            menu.close();
        } else if let Some(guard) = guards.after.get() {
            let _ = guard.focus();
        }
    });
    let style = style! { "clip-path" => "inset(50%)", "position" => "fixed", "top" => "0", "left" => "0" };
    jsx! {
        <>
            <Guard outside at={before} onFocus={to_before} />
            <span role="group" aria-owns={id} style={style} />
            <Guard outside at={after} onFocus={to_after} />
            {content}
        </>
    }
}

/// Of a submenu: the two in the menu, and the one after its trigger.
#[derive(Clone, Copy, PartialEq)]
struct Guards {
    before: Ref<Option<HtmlElement>>,
    after: Ref<Option<HtmlElement>>,
    last: Ref<Option<HtmlElement>>,
}
static GUARDS: Context<Option<Guards>> = Context::new(|| None);

#[component]
pub fn Backdrop(#[rest] rest: Attrs) -> Node {
    jsx! { <div role="presentation" data-open="" style={style! { "user-select" => "none", "-webkit-user-select" => "none" }} {..rest} /> }
}

/// Keeps the menu next to what it belongs to and tells its style sheet how much room there is.
#[component]
pub fn Positioner(
    /// The trigger, if there is none.
    anchor: Option<Callback<(), Rect>>,
    #[default(Placement::RIGHT_START)] placement: Placement,
    offset: f64,
    #[default(Sides::all(5.0))] padding: Sides,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    let node = use_ref(|| None::<HtmlElement>);
    let Some(menu) = use_context(&MENU) else { return Node::default() };
    let nested = menu.parent.is_some();
    let rtl = is_rtl();
    let avoid = if nested { Avoid::Flip } else { Avoid::Shift };
    let placement = if nested && rtl { Placement::LEFT_START } else { placement };
    let wish = Wish { placement, offset, padding, avoid, rtl };
    let anchor = use_latest(with!((menu) move |()| match &anchor {
        Some(anchor) => anchor.run(),
        None => menu.trigger.borrow().as_deref().map(|trigger| Rect::of(trigger)).unwrap_or_default(),
    }));
    let update = use_latest(with!((menu) move |()| {
        if let Some(positioner) = node.get() {
            place_now(&menu, &positioner, &wish, &anchor);
        }
    }));
    // Known before the effects of the popup inside, which need it.
    let keep = use_callback((), with!((menu) move |element: Option<web::Element>| {
        let element = element.and_then(|element| element.dyn_into::<HtmlElement>().ok());
        menu.positioner.replace(element.clone());
        node.set(element);
    }));
    use_layout_effect((), with!((menu, update) move || {
        let positioner = node.get();
        update.run();
        menu.opened();
        let window = dom::window();
        let again = with!((update) move |_: web::Event| update.run());
        let listeners = vec![
            Listener::with(&window, "scroll", Listen { capture: true, passive: Some(true), once: false }, again.clone()),
            Listener::new(&window, "resize", again),
        ];
        let above = menu.parent.as_ref().and_then(|parent| parent.popup.borrow().clone());
        let watched = [positioner, menu.trigger.borrow().clone(), above];
        let watched: Vec<&web::Element> = watched.iter().flatten().map(|element| element.unchecked_ref()).collect();
        let sizes = ResizeWatch::new(&watched, move |_| update.run());
        move || drop((listeners, sizes))
    }));
    use_layout_effect(Always, move || update.run());
    let shown = menu.shown_at.get();
    let side = logical_side(shown.placement.side, nested && rtl);
    let inert = style! { "position" => "fixed", "inset" => "0", "user-select" => "none", "-webkit-user-select" => "none" };
    let style = style! {
        "position" => "fixed", "left" => "0", "top" => "0",
        "--available-width" => "100vw", "--available-height" => "100vh",
    };
    jsx! {
        <>
            {(!nested).then(|| jsx! { <div role="presentation" data-base-ui-inert="" style={inert} /> })}
            <div ref={keep} role="presentation" data-open="" data-side={side} data-align={align_name(shown.placement)}
                data-anchor-hidden={shown.anchor_hidden.then_some("")} data-nested={nested.then_some("")}
                data-instant={menu.instant.get().then_some("click")} style={style} {..rest}>
                {children}
            </div>
        </>
    }
}

fn align_name(placement: Placement) -> &'static str {
    match placement.align {
        Some(Align::Start) => "start",
        Some(Align::End) => "end",
        None => "center",
    }
}

fn place_now(menu: &MenuRef, positioner: &HtmlElement, wish: &Wish, anchor: &Callback<(), Rect>) {
    let root = dom::document().document_element();
    let (width, height) = root.map_or((0, 0), |root| (root.client_width(), root.client_height()));
    let window = Rect { x: 0.0, y: 0.0, width: width.into(), height: height.into() };
    let ratio = dom::window().device_pixel_ratio().max(0.1);
    let snap = |length: f64| (length * ratio).round() / ratio;
    let style = positioner.style();
    let set = |name: &str, value: String| {
        let _ = style.set_property(name, &value);
    };
    // Telling the room there is can change the size once more.
    for _ in 0..3 {
        let at = anchor.run();
        let size = (positioner.offset_width(), positioner.offset_height());
        let placed: Placed = place(wish, at, (size.0.into(), size.1.into()), window);
        set("transform", format!("translate({}px, {}px)", snap(placed.x), snap(placed.y)));
        if ratio >= 1.5 {
            set("will-change", "transform".into());
        }
        set("--available-width", format!("{}px", placed.available_width));
        set("--available-height", format!("{}px", placed.available_height));
        set("--anchor-width", format!("{}px", snap(at.right()) - snap(at.x)));
        set("--anchor-height", format!("{}px", snap(at.bottom()) - snap(at.y)));
        set("--transform-origin", format!("{} {}", placed.origin.0.css(), placed.origin.1.css()));
        menu.shown_at.set(ShownAt { placement: placed.placement, anchor_hidden: placed.anchor_hidden });
        if size == (positioner.offset_width(), positioner.offset_height()) {
            break;
        }
    }
}

/// The list itself, with the keys, the focus and what closes it.
#[component]
pub fn Popup(children: Node, #[rest] rest: Attrs) -> Node {
    let node = use_ref(|| None::<HtmlElement>);
    let guards = use_context(&GUARDS);
    let Some(menu) = use_context(&MENU) else { return Node::default() };
    let nested = menu.parent.is_some();
    let rtl = is_rtl();
    let inside = use_memo((), || Rc::new(Inside::default()));

    use_layout_effect((), with!((menu) move || {
        let popup = node.get();
        menu.popup.replace(popup.clone());
        focus::remember(focus::active_element());
        let first = (!nested).then_some(popup).flatten();
        // Not before everything else that this step does is over.
        view::queue_microtask(move || {
            if let Some(popup) = first {
                if !focus::is_in(&popup) {
                    let start = tabbable(&popup).first().cloned().unwrap_or(popup);
                    focus::enqueue(Some(start.clone()), false, false);
                }
            }
        });
        if menu.moving.start_at_first.replace(false) {
            menu.active.set(keys::first_enabled(&menu));
        }
        move || { menu.popup.take(); }
    }));
    use_effect((), with!((menu, inside) move || {
        let undo = menu.positioner.borrow().clone().map(|positioner| mark_others::mark_others(&positioner, !nested));
        let presses = close_on_outside_press(&menu, inside);
        move || {
            drop(presses);
            if let Some(undo) = undo {
                undo();
            }
        }
    }));
    let hover_enabled = nested && menu.hover.enabled.get();
    use_layout_effect(hover_enabled, with!((menu) move || {
        let popup = node.get().filter(|_| hover_enabled)?;
        if menu.was_opened_by_hover() {
            // The ref of the element around this one is told only after this effect.
            let around = popup.parent_element().and_then(|around| around.dyn_into().ok());
            menu.positioner.borrow_mut().get_or_insert_with(|| around.unwrap_or_else(|| popup.clone()));
            menu.raise_shield();
        }
        Some(hover::watch_popup(&menu, &popup))
    }));

    let key = with!((menu) move |event: KeyboardEvent| {
        keys::key_in_popup(&menu, &event);
        // A root without anything to go to keeps the focus.
        let is_tab = event.key() == "Tab" && !nested;
        if is_tab && node.get().is_some_and(|popup| tabbable(&popup).is_empty()) {
            event.prevent_default();
            event.stop_propagation();
        }
    });
    let focus_out = with!((menu) move |event: FocusEvent| {
        let to = node_of(event.related_target());
        let on_trigger = to.is_some() && menu.trigger.borrow().as_ref().is_some_and(|trigger| trigger.contains(to.as_ref()));
        if !on_trigger && !menu.holds(to.as_ref()) {
            menu.typing.left();
        }
    });
    let mark = with!((inside) move |_: AnyEvent| inside.mark());
    let own = Attrs::new()
        .on("keydown", key)
        .on("focusout", focus_out)
        .on("pointermove", with!((menu) move |_: PointerEvent| menu.moving.by_pointer.set(true)))
        .on("mousemove", with!((menu) move |_: MouseEvent| {
            menu.hover.moved.set(true);
            if nested {
                menu.set_hover_enabled(false);
            }
        }))
        .on("click", with!((menu) move |_: MouseEvent| menu.set_hover_enabled(false)))
        .on_capture("pointerdown", mark.clone())
        .on_capture("mousedown", mark);

    let shown = menu.shown_at.get().placement;
    let side = logical_side(shown.side, nested && rtl);
    let (to_first, to_last) = guard_moves(&menu, node, guards);
    jsx! {
        <>
            <Guard at={guards.map(|guards| guards.before)} onFocus={to_first} />
            <div ref={node} role="menu" tabIndex={-1} id={menu.popup_id.clone()} data-base-ui-focusable="" data-open=""
                data-side={side} data-align={align_name(shown)} data-nested={nested.then_some("")}
                data-instant={menu.instant.get().then_some("click")} data-rootownerid={menu.root_id.clone()}
                {..rest.merge_both(own)}>
                {children}
            </div>
            <Guard at={guards.map(|guards| guards.after)} onFocus={to_last} />
            <Highlight menu={menu.clone()} />
        </>
    }
}

type Move = Callback<Option<web::Node>>;

/// What the guards before and after the list do with the focus.
fn guard_moves(menu: &MenuRef, popup: Ref<Option<HtmlElement>>, guards: Option<Guards>) -> (Move, Move) {
    let menu = menu.clone();
    if menu.parent.is_none() {
        let to = move |last: bool| {
            let list = popup.get().map(|popup| tabbable(&popup)).unwrap_or_default();
            let element = if last { list.last().cloned() } else { list.first().cloned() };
            focus::enqueue(element, false, true);
        };
        return (Callback::new(move |_| to(true)), Callback::new(move |_| to(false)));
    }
    let from_outside = with!((menu) move |from: &Option<web::Node>| {
        from.is_some() && !menu.portal.borrow().as_ref().is_some_and(|portal| portal.contains(from.as_ref()))
    });
    let trigger = menu.trigger.borrow().clone();
    let to_first = with!((menu, from_outside, trigger) move |from: Option<web::Node>| {
        if from_outside(&from) {
            focus::focus_next_tabbable(1, trigger.clone());
        } else if let Some(trigger) = &trigger {
            let _ = trigger.focus();
            menu.close();
        }
    });
    let to_last = move |from: Option<web::Node>| {
        if from_outside(&from) {
            focus::focus_next_tabbable(-1, trigger.clone());
        } else if let Some(guard) = guards.and_then(|guards| guards.last.get()) {
            focus_quietly(&guard);
        }
    };
    (Callback::new(to_first), Callback::new(to_last))
}

/// Shows nothing; apart so that the menu need not render again for each step of the highlight.
#[component]
fn Highlight(menu: MenuRef) -> Node {
    let active = menu.active.get();
    use_layout_effect(active, move || keys::follow_highlight(&menu, active));
    Node::default()
}
