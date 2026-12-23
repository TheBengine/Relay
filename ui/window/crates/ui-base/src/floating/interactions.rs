// SPDX-License-Identifier: AGPL-3.0-or-later
// After useInteractions, useClick, useRole and useDismiss of @floating-ui/react

use super::elements::*;
use super::use_floating::{Elements, Floating};
use super::Placement;
use crate::utils::later;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use view::prelude::*;
use view::web::Element;

/// Why something opens or closes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    Hover,
    SafePolygon,
    Focus,
    Click,
    EscapeKey,
    OutsidePress,
    FocusOut,
    /// The button that only screen readers see.
    HiddenDismiss,
}

/// What `on_open_change` is told.
#[derive(Clone)]
pub struct OpenChange {
    pub open: bool,
    pub event: Option<web::Event>,
    pub reason: Reason,
}

/// The source's `dataRef`.
#[derive(Default)]
pub(crate) struct Shared {
    /// What opened it.
    pub open_event: Option<web::Event>,
    pub inside_react_tree: bool,
    pub open: bool,
    /// The pointer got from the reference to the floating thing.
    pub landed: Rc<Cell<bool>>,
    /// As of the last render.
    pub latest: Option<(Placement, Elements)>,
}

/// Tells the hooks of one floating thing of each other: `events.on('openchange', ...)`.
#[derive(Clone, Default)]
pub(crate) struct Bus(Rc<BusInner>);
type Told = Rc<dyn Fn(&OpenChange)>;
#[derive(Default)]
struct BusInner {
    next: Cell<u32>,
    told: RefCell<Vec<(u32, Told)>>,
}
impl PartialEq for Bus {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
pub(crate) struct Hearing(Weak<BusInner>, u32);
impl Drop for Hearing {
    fn drop(&mut self) {
        if let Some(bus) = self.0.upgrade() {
            bus.told.borrow_mut().retain(|(id, _)| *id != self.1);
        }
    }
}
impl Bus {
    pub fn tell(&self, change: &OpenChange) {
        let told: Vec<Told> = self.0.told.borrow().iter().map(|(_, told)| told.clone()).collect();
        told.iter().for_each(|told| told(change));
    }
    pub fn on_change(&self, told: impl Fn(&OpenChange) + 'static) -> Hearing {
        let id = self.0.next.replace(self.0.next.get() + 1);
        self.0.told.borrow_mut().push((id, Rc::new(told)));
        Hearing(Rc::downgrade(&self.0), id)
    }
}
impl view::IntoCleanup for Hearing {
    fn into_cleanup(self) -> Cleanup {
        Cleanup::new(move || drop(self))
    }
}

/// What one hook adds to the reference and to the floating element.
#[derive(Clone, Default)]
pub struct Interaction {
    pub reference: Attrs,
    pub floating: Attrs,
}

/// What [`use_interactions`] answers; spread it: `<button {..props.reference(Attrs::new())}>`.
pub struct Interactions(Vec<Interaction>);

/// `useInteractions([click, dismiss, role])`: every hook's handlers run, in this order.
pub fn use_interactions(list: impl IntoIterator<Item = Interaction>) -> Interactions {
    Interactions(list.into_iter().collect())
}

impl Interactions {
    /// `getReferenceProps(own)`: what `own` says wins, its handlers run last.
    pub fn reference(&self, own: Attrs) -> Attrs {
        self.0.iter().fold(Attrs::new(), |all, one| all.chain(one.reference.clone())).chain(own)
    }
    /// `getFloatingProps(own)`.
    pub fn floating(&self, own: Attrs) -> Attrs {
        let first = Attrs::new().set("tabindex", -1).set(FOCUSABLE, "");
        self.0.iter().fold(first, |all, one| all.chain(one.floating.clone())).chain(own)
    }
}

/// Marks the element that gets the focus inside of one that is only placed.
pub(crate) const FOCUSABLE: &str = "data-floating-ui-focusable";
pub(crate) const FOCUS_GUARD: &str = "data-floating-ui-focus-guard";
pub(crate) const INERT: &str = "data-floating-ui-inert";
const TYPEABLE: &str =
    "input:not([type='hidden']):not([disabled]),[contenteditable]:not([contenteditable='false']),textarea:not([disabled])";

pub(crate) fn is_typeable(element: &Element) -> bool {
    as_html(element).is_some() && element.matches(TYPEABLE).unwrap_or(false)
}

/// The innermost target, also inside a shadow root.
pub(crate) fn target_of(event: &web::Event) -> Option<web::Node> {
    let first = event.composed_path().get(0);
    // The window is no node.
    js_sys::Reflect::has(&first, &"nodeType".into()).ok().filter(|is| *is).map(|_| first.unchecked_into())
}
pub(crate) fn is_target_within(event: &web::Event, element: Option<&Element>) -> bool {
    element.is_some_and(|element| event.composed_path().includes(element, 0))
}
/// Handlers of `view` get the innermost target already.
fn target_is(event: &web::Event, tag: &str) -> bool {
    event.target().is_some_and(|target| {
        as_element(target.unchecked_ref()).is_some_and(|element| as_html(element).is_some() && is_named(element, &[tag]))
    })
}

/// `useClick(context)`: a click, Enter or the space bar opens and closes.
pub fn use_click(floating: &Floating) -> Interaction {
    let floating = floating.clone();
    let pointer = use_ref(|| None::<String>);
    let space_down = use_ref(|| false);
    let open = floating.open;
    let toggle = with!((floating) move |event: &web::Event, only_click: bool| {
        let opened_by = floating.shared.with(|shared| shared.open_event.as_ref().map(|event| event.type_()));
        let closes = open && (!only_click || opened_by.is_none_or(|kind| kind == "click"));
        floating.change_open(!closes, Some(event), Reason::Click);
    });
    let ignores_space = floating.elements.dom_reference.as_ref().is_some_and(is_typeable);
    let reference = Attrs::new()
        .on("pointerdown", move |e: PointerEvent| pointer.set(Some(e.pointer_type())))
        .on("click", with!((toggle) move |e: MouseEvent| toggle(&e, true)))
        .on("keydown", with!((toggle) move |e: KeyboardEvent| {
            pointer.set(None);
            if e.default_prevented() || target_is(&e, "button") {
                return;
            }
            if e.key() == " " && !ignores_space {
                e.prevent_default();
                space_down.set(true);
            }
            if !target_is(&e, "a") && e.key() == "Enter" {
                toggle(&e, false);
            }
        }))
        .on("keyup", move |e: KeyboardEvent| {
            if e.default_prevented() || target_is(&e, "button") || ignores_space {
                return;
            }
            if e.key() == " " && space_down.replace(false) {
                toggle(&e, false);
            }
        });
    Interaction { reference, floating: Attrs::new() }
}

/// `useRole(context, {role})`: tells screen readers what opens.
pub fn use_role(floating: &Floating, role: &'static str) -> Interaction {
    let id = floating_focus_element(floating.elements.floating.as_ref()).map(|element| element.id());
    let id = id.filter(|id| !id.is_empty()).map_or(floating.id.clone(), Str::from);
    if role == "tooltip" {
        return Interaction {
            reference: Attrs::new().set("aria-describedby", floating.open.then(|| id.clone())),
            floating: Attrs::new().set("id", id).set("role", role),
        };
    }
    Interaction {
        reference: Attrs::new()
            .set("aria-expanded", if floating.open { "true" } else { "false" })
            .set("aria-haspopup", if role == "alertdialog" { "dialog" } else { role })
            .set("aria-controls", floating.open.then(|| id.clone())),
        floating: Attrs::new().set("id", id).set("role", role),
    }
}

pub(crate) fn floating_focus_element(floating: Option<&Element>) -> Option<Element> {
    let floating = floating?;
    if floating.has_attribute(FOCUSABLE) {
        return Some(floating.clone());
    }
    Some(floating.query_selector(&format!("[{FOCUSABLE}]")).ok().flatten().unwrap_or_else(|| floating.clone()))
}

/// What [`use_dismiss`] listens to.
#[derive(Clone, Copy, PartialEq)]
pub struct Dismiss {
    pub enabled: bool,
    pub escape_key: bool,
    pub outside_press: bool,
}
impl Default for Dismiss {
    fn default() -> Self {
        Self { enabled: true, escape_key: true, outside_press: true }
    }
}

/// `useDismiss(context, {escapeKey, outsidePress})`: Escape and pressing somewhere else close it.
pub fn use_dismiss(floating: &Floating, how: Dismiss) -> Interaction {
    let floating = floating.clone();
    let composing = use_ref(|| false);
    let composing_ends = use_ref(|| None::<Timer>);
    let on_escape = use_latest(with!((floating) move |event: web::KeyboardEvent| {
        if !floating.open || !how.enabled || !how.escape_key || event.key() != "Escape" || composing.get() {
            return false;
        }
        event.stop_propagation();
        floating.change_open(false, Some(&event), Reason::EscapeKey);
        true
    }));
    let on_press = use_latest(with!((floating) move |event: web::MouseEvent| {
        let inside_tree = floating.shared.update(|shared| std::mem::take(&mut shared.inside_react_tree));
        if !inside_tree && !is_not_outside(&floating, &event) {
            floating.change_open(false, Some(&event), Reason::OutsidePress);
        }
    }));
    let deps = (floating.elements.clone(), floating.open, how);
    use_effect(deps, with!((floating, on_escape) move || {
        if !floating.open || !how.enabled {
            return Vec::new();
        }
        let document = floating.document();
        let mut listeners = Vec::new();
        if how.escape_key {
            listeners.push(Listener::new(&document, "keydown", move |event: web::KeyboardEvent| {
                on_escape.call(event);
            }));
            listeners.push(Listener::new(&document, "compositionstart", move |_: web::Event| {
                later(composing_ends.take());
                composing.set(true);
            }));
            listeners.push(Listener::new(&document, "compositionend", move |_: web::Event| {
                later(composing_ends.replace(Some(Timer::after(0, move || composing.set(false)))));
            }));
        }
        if how.outside_press {
            listeners.push(Listener::new(&document, "pointerdown", move |event: web::MouseEvent| on_press.call(event)));
        }
        listeners
    }));
    use_effect(how.outside_press, with!((floating) move || floating.shared.update(|shared| shared.inside_react_tree = false)));
    if !how.enabled {
        return Interaction::default();
    }
    let escape = move |e: KeyboardEvent| {
        if on_escape.call(e.native().clone()) {
            e.stop_propagation();
        }
    };
    let shared = floating.shared;
    Interaction {
        reference: Attrs::new().on("keydown", escape.clone()),
        floating: Attrs::new()
            .on("keydown", escape)
            .on_capture("pointerdown", move || shared.update(|shared| shared.inside_react_tree = true)),
    }
}

/// A press on something that was put on the page later, on a scrollbar, or inside.
fn is_not_outside(floating: &Floating, event: &web::MouseEvent) -> bool {
    let own = floating.elements.floating.as_ref();
    let target = target_of(event);
    let target = target.as_ref().and_then(as_element);
    if let Some(target) = target {
        let mut top = target.clone();
        while !is_last(&top) {
            let parent = parent_node(&top);
            match as_element(&parent).filter(|parent| !is_last(parent)) {
                Some(parent) => top = parent.clone(),
                None => break,
            }
        }
        let markers = floating.document().query_selector_all(&format!("[{INERT}]")).ok();
        let markers: Vec<web::Node> = markers.iter().flat_map(|list| (0..list.length()).filter_map(|n| list.get(n))).collect();
        let is_foreign = !markers.is_empty()
            && !target.matches("html,body").unwrap_or(false)
            && !contains(Some(target), own.map(AsRef::as_ref))
            && markers.iter().all(|marker| !contains(Some(&top), Some(marker)));
        if is_foreign || (own.is_some() && is_on_scrollbar(target, event)) {
            return true;
        }
    }
    is_target_within(event, own) || is_target_within(event, floating.elements.dom_reference.as_ref())
}

fn is_on_scrollbar(target: &Element, event: &web::MouseEvent) -> bool {
    let Some(html) = as_html(target) else { return false };
    let (last, css) = (is_last(target), Css::of(target));
    let scrolls = |name: &str| last || matches!(css.get(name).as_str(), "auto" | "scroll");
    let over_x = scrolls("overflow-x") && html.client_width() > 0 && html.scroll_width() > html.client_width();
    let over_y = scrolls("overflow-y") && html.client_height() > 0 && html.scroll_height() > html.client_height();
    let on_vertical = over_y
        && if css.is("direction", "rtl") {
            event.offset_x() <= html.offset_width() - html.client_width()
        } else {
            event.offset_x() > html.client_width()
        };
    on_vertical || (over_x && event.offset_y() > html.client_height())
}
