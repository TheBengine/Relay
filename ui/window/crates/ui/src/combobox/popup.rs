// SPDX-License-Identifier: AGPL-3.0-or-later
// After ComboboxPortal, ComboboxPositioner, ComboboxPopup, ComboboxList and ComboboxItem of @base-ui/react

use super::form_combobox::ComboboxMenuPlacement;
use super::hide_others::hide_others;
use super::input::{active_item, close_by_escape, visually_hidden, DismissButton};
use super::root::{click_item, Reason, Root, Transition};
use ui_base::floating::{
    arrow, custom, offset, size, use_floating, AutoUpdate, CrossAxis, Flip, FloatingOptions, Limit, Middleware, Overflow,
    Placing, Placement, Reference, Shift, Side, Sides, Step, Strategy, Align,
};
use view::prelude::*;
use view::web::Element;

/// On the popup itself.
pub(super) const FOCUSABLE: &str = "data-base-ui-focusable";
const SIDE_OFFSET: f64 = 4.0;
const PADDING: f64 = 12.0;

fn flag(on: bool) -> Option<&'static str> {
    on.then_some("")
}

pub(super) fn side_name(side: Side) -> &'static str {
    if side == Side::Top { "top" } else { "bottom" }
}

/// A place at the end of `container`, once there is something to show.
#[component]
pub(super) fn ComboboxPortal(root: Root, container: Option<HtmlElement>, children: Node, #[rest] rest: Attrs) -> Node {
    let id = use_id();
    let place = use_state(|| None::<HtmlElement>);
    let mounted = root.mounted;
    use_layout_effect((container.clone(), mounted), move || {
        place.set(mounted.then(|| container.unwrap_or_else(dom::body)));
    });
    match place.get().filter(|_| mounted) {
        Some(place) => portal(jsx!(<div id={id} {..rest} {..Attrs::new().set("data-base-ui-portal", "")}>{children}</div>), &place),
        None => Node::Empty,
    }
}

/// The room there is and the size of the field, for the style sheet.
fn write_sizes(at: &Placing, room: ui_base::floating::Available) {
    let style = at.floating.unchecked_ref::<HtmlElement>().style();
    let ratio = Some(dom::window().device_pixel_ratio()).filter(|ratio| *ratio != 0.0).unwrap_or(1.0);
    let reference = &at.rects.reference;
    let on_pixels = |from: f64, length: f64| {
        let round = ui_base::utils::js::round;
        (round((from + length) * ratio) - round(from * ratio)) / ratio
    };
    for (name, value) in [
        ("--available-width", room.width),
        ("--available-height", room.height),
        ("--anchor-width", on_pixels(reference.x, reference.width)),
        ("--anchor-height", on_pixels(reference.y, reference.height)),
    ] {
        let _ = style.set_property(name, &format!("{value}px"));
    }
}

fn write_origin(at: &Placing, covers: bool, side_offset: f64) -> Step {
    let shift = at.data.shift.map_or((0.0, 0.0), |shift| (shift.x, shift.y));
    let across = if shift.0.abs() <= 1.0 {
        if (at.placement.align == Some(Align::Start)) == at.is_rtl() { "100%".to_owned() } else { "0%".to_owned() }
    } else {
        format!("{}px", at.data.arrow.and_then(|arrow| arrow.x).unwrap_or(0.0))
    };
    let reference = &at.rects.reference;
    let along = if covers && shift.1.abs() > side_offset {
        format!("{}px", reference.y + reference.height / 2.0 - at.y)
    } else if at.placement.side == Side::Top {
        format!("calc(100% + {side_offset}px)")
    } else {
        format!("{}px", -side_offset)
    };
    let _ = at.floating.unchecked_ref::<HtmlElement>().style().set_property("--transform-origin", &format!("{across} {along}"));
    Step::default()
}

/// Stands beside the field and says where: useAnchorPositioning with `align: 'shift'`.
#[component]
pub(super) fn ComboboxPositioner(
    root: Root,
    #[default(ComboboxMenuPlacement::Auto)] menu_placement: ComboboxMenuPlacement,
    #[default(SIDE_OFFSET)] side_offset: f64,
    #[default(Align::Start)] align: Align,
    /// Where it goes when there is room on both sides.
    #[default(Side::Bottom)] preferred_side: Side,
    popup_class: Str,
    #[default(Style::default())] popup_style: Style,
    /// More for the popup itself.
    #[default(Attrs::new())] popup: Attrs,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    let wanted = if menu_placement == ComboboxMenuPlacement::Top { Side::Top } else { preferred_side };
    let flips = menu_placement == ComboboxMenuPlacement::Auto;
    // Once turned over it stays so until it closes.
    let turned = use_state(|| None::<Side>);
    let side = turned.get().unwrap_or(wanted);
    let no_arrow = use_memo((), || dom::document().create_element("div").ok().map(|element| element.unchecked_into::<HtmlElement>()));
    let covers = use_ref(|| false);
    covers.set(!flips);
    let all = Overflow::padding(PADDING);
    let extra = |of: Side| PADDING + 1.0 + f64::from(u8::from(wanted == of));
    let edges = Sides { top: extra(Side::Bottom), bottom: extra(Side::Top), left: PADDING + 1.0, right: PADDING + 1.0 };
    let mut middleware: Vec<Middleware> = vec![
        offset(side_offset),
        Shift { overflow: all.clone(), main_axis: true, cross_axis: !flips, limit: Some(Limit::default()) }.into(),
        Flip { overflow: Overflow::padding(edges), main_axis: flips, cross_axis: CrossAxis::Ignore, ..Flip::default() }.into(),
        size(all, write_sizes),
    ];
    middleware.extend(no_arrow.map(arrow));
    middleware.push(custom(move |at| write_origin(at, covers.get(), side_offset)));
    middleware.push(Middleware::Hide(Overflow::default()));
    let floating = use_floating(FloatingOptions {
        placement: Placement { side, align: Some(align) },
        strategy: Strategy::Fixed,
        middleware,
        while_mounted: Some(AutoUpdate::default()),
        ..FloatingOptions::default()
    });
    let anchor = if root.is_input_inside { root.trigger.get() } else { root.group.get().or_else(|| root.input.get()) };
    let set_reference = floating.set_position_reference.clone();
    use_layout_effect(anchor.clone(), move || set_reference.call(anchor.map(Reference::Element)));
    let (is_positioned, shown) = (floating.is_positioned, floating.placement);
    use_layout_effect((is_positioned, shown.side, side), move || {
        if is_positioned && shown.side != side {
            turned.set(Some(shown.side));
        }
    });
    let popup_side = root.popup_side;
    use_layout_effect(shown.side, move || popup_side.set(shown.side));

    let positioner = root.positioner;
    let place = use_callback((), move |element: Option<Element>| positioner.set(element));
    let still = (root.transition == Some(Transition::Starting)).then_some("none");
    let style = if is_positioned { floating.styles() } else { style! { "position" => "fixed", "top" => "0", "left" => "0", "opacity" => "0" } };
    let style = style.merge(style! {
        "--available-width" => "100vw", "--available-height" => "100vh",
        "pointer-events" => (!root.open).then_some("none"), "transition" => still,
    });
    let state = Attrs::new()
        .set("data-open", flag(root.open))
        .set("data-closed", flag(!root.open))
        .set("data-side", side_name(shown.side))
        .set("data-align", if align == Align::End { "end" } else { "start" })
        .set("data-anchor-hidden", flag(floating.data.hide.reference_hidden))
        .set("data-empty", flag(root.is_empty()));
    let rest = rest.refer(place).refer(floating.set_floating.clone());
    let popup_style = popup_style.merge(style! { "transition" => still });
    let guards = root.open && (root.is_input_inside || root.trigger_is_reference.get());
    use_leaving(&root);
    let focus = with!((root) move |event: FocusEvent| {
        let target = event.target_element();
        let is_list = untracked(|| root.list.get()).is_some_and(|list| list.contains(target.as_deref()));
        if is_list || target == Some(event.current_target()) {
            root.focus_field();
        }
    });
    let escape = with!((root) move |event: KeyboardEvent| {
        if event.key() == "Escape" && root.open {
            close_by_escape(&root, &event);
        }
    });
    let guard = |is_after: bool| jsx! {
        <span onFocus={with!((root) move |event: FocusEvent| if root.is_input_inside { leave_by_tab(&root, is_after, &event) })}
            data-type="inside" tabIndex={0} aria-hidden="true" {..Attrs::new().set("data-base-ui-focus-guard", "")} style={visually_hidden(true)} />
    };
    jsx! {
        <div role="presentation" {..state.clone()} {..rest} style={style}>
            {guards.then(|| guard(false))}
            <div role="presentation" tabIndex={-1} {..state} {..Attrs::new().set(FOCUSABLE, "")} ref={root.popup}
                className={popup_class} style={popup_style}
                data-starting-style={Transition::attribute(root.transition, Transition::Starting)}
                data-ending-style={Transition::attribute(root.transition, Transition::Ending)}
                onFocus={focus} onKeyDown={escape} data-flx="ui.form.combobox.popup" {..popup}
            >
                {children}
            </div>
            {(!root.is_input_inside).then(|| jsx!(<DismissButton root={&root} target={root.end_dismiss} />))}
            {guards.then(|| guard(true))}
        </div>
    }
}

/// Tab goes on from the button that opened it.
fn leave_by_tab(root: &Root, is_after: bool, event: &FocusEvent) {
    let Some(trigger) = untracked(|| root.trigger.get()) else { return };
    let elements = ui_base::accessibility::tabbable_elements(&dom::body());
    let is_own = |element: &HtmlElement| element.closest("[data-base-ui-portal]").ok().flatten().is_some() || element.has_attribute("data-base-ui-focus-guard");
    let elements = elements.into_iter().filter(|element| !is_own(element)).collect::<Vec<_>>();
    let at = elements.iter().position(|element| *element == *trigger.unchecked_ref::<HtmlElement>());
    let next = at.and_then(|at| if is_after { at.checked_add(1) } else { at.checked_sub(1) });
    if let Some(next) = next.and_then(|next| elements.get(next)) {
        let _ = next.focus();
    }
    root.set_open_by(false, Reason::FocusOut, event);
}

/// What closes it from elsewhere: Escape, pressing outside, and the focus going on (useDismiss, FloatingFocusManager).
fn use_leaving(root: &Root) {
    let is_open = root.open;
    let floating = root.positioner.get();
    let by_trigger = root.trigger_is_reference.get();
    let field = root.input.get();
    let newest = use_ref(|| root.clone());
    newest.set(root.clone());

    let deps = (is_open, floating.clone(), field.clone(), by_trigger);
    use_effect(deps.clone(), with!((floating, field) move || {
        let floating = floating.filter(|_| is_open)?;
        let root = newest.get();
        if root.is_input_inside {
            return Some(hide_others(&floating, None));
        }
        let mut keep: Vec<Element> = vec![floating.clone()];
        keep.extend([root.start_dismiss.get(), root.end_dismiss.get(), field.filter(|_| !by_trigger)].into_iter().flatten());
        let guards = floating.query_selector_all("[data-base-ui-focus-guard]").ok();
        keep.extend(guards.iter().flat_map(|all| (0..all.length()).filter_map(|n| all.item(n)).map(|guard| guard.unchecked_into())));
        Some(hide_others(&floating, Some(keep)))
    }));

    use_effect((is_open, floating.clone()), with!((floating) move || {
        let floating = floating.filter(|_| is_open)?;
        let document = floating.owner_document()?;
        let press = with!((floating) move |event: web::Event| {
            let root = newest.get();
            let target = event.composed_path().get(0).dyn_into::<Element>().ok();
            if root.open && is_outside(&root, &floating, target.as_ref(), &event) {
                root.set_open_by(false, Reason::OutsidePress, &event);
            }
        });
        let escape = move |event: web::KeyboardEvent| {
            let root = newest.get();
            if event.key() == "Escape" && root.open && !event.is_composing() {
                root.set_open_by(false, Reason::EscapeKey, &event);
                event.prevent_default();
                event.stop_propagation();
            }
        };
        Some(vec![
            Listener::with(&document, "pointerdown", Listen::CAPTURE, press.clone()),
            Listener::with(&document, "mousedown", Listen::CAPTURE, press),
            Listener::new(&document, "keydown", escape),
        ])
    }));

    use_effect(deps, move || {
        let (Some(floating), Some(field)) = (floating, field) else { return Vec::new() };
        // Pressing the field again may move the focus for a moment.
        let is_pressing = std::rc::Rc::new(std::cell::RefCell::new(None::<Timer>));
        let left = with!((is_pressing, floating) move |event: web::FocusEvent| {
            let Some(to) = event.related_target().and_then(|to| to.dyn_into::<Element>().ok()) else { return };
            view::queue_microtask(with!((is_pressing, floating) move || {
                let root = newest.get();
                let is_around = |element: &Option<Element>| element.as_ref().is_some_and(|element| element.contains(Some(&to)));
                let reference = if by_trigger || root.is_input_inside { root.trigger } else { root.input };
                let is_own = to.contains(Some(&floating))
                    || to.closest("[data-base-ui-portal]").ok().flatten().is_some_and(|portal| portal.contains(Some(&floating)))
                    || is_around(&untracked(|| reference.get()))
                    || is_around(&root.start_dismiss.get())
                    || is_around(&root.end_dismiss.get());
                if !by_trigger && !is_own && is_pressing.borrow().is_none() {
                    root.set_open_by(false, Reason::FocusOut, &event);
                }
            }));
        });
        let pressed = with!((is_pressing) move |_: web::Event| {
            let ends = Timer::after(0, with!((is_pressing) move || ui_base::utils::later(is_pressing.take())));
            ui_base::utils::later(is_pressing.replace(Some(ends)));
        });
        vec![
            Listener::new(&field, "focusout", left.clone()),
            Listener::new(&field, "pointerdown", pressed),
            Listener::new(&floating, "focusout", left),
        ]
    });
}

/// Whether pressing there closes the popup.
fn is_outside(root: &Root, floating: &Element, target: Option<&Element>, event: &web::Event) -> bool {
    let Some(target) = target else { return true };
    let own = untracked(|| [Some(floating.clone()), root.input.get(), root.trigger.get(), root.clear.get(), root.group.get()]);
    if own.into_iter().flatten().any(|element| element.contains(Some(target))) {
        return false;
    }
    // What came to the page after the popup opened lies above it.
    let page = target.owner_document();
    let body = page.as_ref().and_then(|page| page.body());
    let is_page = body.as_deref() == Some(target) || page.and_then(|page| page.document_element()).as_ref() == Some(target);
    if let (false, Some(body)) = (is_page, body) {
        let top = std::iter::successors(Some(target.clone()), |element| element.parent_element())
            .find(|element| element.parent_element().as_ref() == Some(&*body));
        let is_marked = |top: Element| top.matches("[data-base-ui-inert]").unwrap_or(false) || matches!(top.query_selector("[data-base-ui-inert]"), Ok(Some(_)));
        let any = matches!(body.query_selector("[data-base-ui-inert]"), Ok(Some(_)));
        if any && !top.is_some_and(is_marked) && !target.contains(Some(floating)) {
            return false;
        }
    }
    !is_on_scrollbar(target, event.unchecked_ref(), is_page)
}

fn is_on_scrollbar(target: &Element, event: &web::MouseEvent, is_page: bool) -> bool {
    let Ok(Some(style)) = dom::window().get_computed_style(target) else { return false };
    let value = |name: &str| style.get_property_value(name).unwrap_or_default();
    let scrolls = |name: &str| is_page || { let value = value(name); value.contains("auto") || value.contains("scroll") };
    let (width, height) = (target.client_width(), target.client_height());
    let bar = target.dyn_ref::<HtmlElement>().map_or(0, |element| element.offset_width() - width);
    let on_vertical = if value("direction") == "rtl" { event.offset_x() <= bar } else { event.offset_x() > width };
    let vertical = scrolls("overflow-y") && height > 0 && target.scroll_height() > height && on_vertical;
    let horizontal = scrolls("overflow-x") && width > 0 && target.scroll_width() > width && event.offset_y() > height;
    vertical || horizontal
}

#[component]
pub(super) fn ComboboxList(root: Root, children: Node, #[rest] rest: Attrs) -> Node {
    let list = root.list;
    let place = use_callback((), move |element: Option<Element>| list.set(element));
    let on_key_down = with!((root) move |event: KeyboardEvent| {
        if root.disabled {
            return;
        }
        if let ("Enter", Some(active)) = (event.key().as_str(), untracked(|| root.active.get())) {
            event.prevent_default();
            event.stop_propagation();
            click_item(&root, active);
        }
        root.navigation.list_key_down.call(event);
    });
    let navigation = root.navigation.clone();
    jsx! {
        <div {..rest} ref={place} id={&root.list_id} role="listbox" tabIndex={-1}
            aria-activedescendant={active_item(&root).filter(|_| root.is_input_inside || root.trigger_is_reference.get())} data-empty={flag(root.is_empty())}
            onKeyDown={on_key_down} onPointerMove={move |_: PointerEvent| navigation.pointer_moved()}>
            {children}
        </div>
    }
}

/// How an item stands, for its class names.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct ItemState {
    pub selected: bool,
    pub highlighted: bool,
    pub disabled: bool,
}

/// `index` counts what is shown, `place` all options.
#[component]
pub(super) fn ComboboxItem(
    root: Root,
    index: usize,
    place: usize,
    is_disabled: bool,
    class_name: Callback<ItemState, Str>,
    children: Node,
    #[rest] rest: Attrs,
) -> Node {
    let active = root.active;
    let highlighted = use_computed(index, move || active.get() == Some(index));
    let disabled = is_disabled || root.disabled;
    let selected = root.selected == Some(place);
    let pointer_down = root.pointer_down_item;
    let (navigation, leaving) = (root.navigation.clone(), root.navigation.item_pointer_leave.clone());
    let id = format!("{}-{index}", root.id);
    let click = with!((root) move |event: MouseEvent| {
        if disabled {
            event.prevent_default();
        } else {
            root.handle_selection(place);
        }
    });
    // The button went down elsewhere and is let go here.
    let mouse_up = move |event: MouseEvent| {
        let started_here = pointer_down.take().as_ref() == Some(&event.current_target());
        if !disabled && event.button() == 0 && !started_here && highlighted {
            root.handle_selection(place);
        }
    };
    jsx! {
        <div {..rest} id={id} role="option" aria-selected={if selected { "true" } else { "false" }}
            aria-disabled={disabled.then_some("true")} data-disabled={flag(disabled)} data-selected={flag(selected)}
            data-highlighted={flag(highlighted)} className={class_name.call(ItemState { selected, highlighted, disabled })}
            onPointerDownCapture={move |event: PointerEvent| {
                if event.is_primary() {
                    pointer_down.set(Some(event.current_target()));
                }
                event.prevent_default();
            }}
            onMouseDown={|event: MouseEvent| event.prevent_default()}
            onMouseMove={move |_: MouseEvent| navigation.item_mouse_move.call(index)}
            onPointerLeave={move |event: PointerEvent| leaving.call(event)}
            onClick={click} onMouseUp={mouse_up}
        >
            {children}
        </div>
    }
}
