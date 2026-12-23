// SPDX-License-Identifier: AGPL-3.0-or-later

//! Events the way React hands them out: one listener per kind on the page's
//! body, then through the tree of components (so a menu in a portal still
//! belongs to the button that opened it), first inwards, then outwards.

use crate::attrs::{Handler, ALSO};
use crate::dom;
use crate::instance::{self, Instance};
use crate::schedule;
use crate::text::Str;
use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use web_sys::{Element, Event};

/// One event on its way.
#[derive(Clone)]
pub struct Fired {
    pub event: Event,
    pub current: Element,
    stopped: Rc<Cell<bool>>,
}

/// An event as a handler sees it: the browser's own (through `Deref`) with
/// React's `currentTarget` and `stopPropagation`.
#[derive(Clone)]
pub struct Ev<T> {
    native: T,
    fired: Fired,
}

pub trait EventArg: 'static {
    fn from_fired(fired: &Fired) -> Self;
}
impl<T: JsCast + Clone + 'static> EventArg for Ev<T> {
    fn from_fired(fired: &Fired) -> Self {
        Self { native: fired.event.clone().unchecked_into(), fired: fired.clone() }
    }
}
/// For a handler that may hand the event on to another: `Handler::call`.
impl EventArg for Fired {
    fn from_fired(fired: &Fired) -> Self {
        fired.clone()
    }
}
impl<T> Deref for Ev<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.native
    }
}
impl<T: JsCast + Clone> Ev<T> {
    /// An event that came as the browser's own, such as through a slot: its target stands for the element whose handler runs.
    pub fn outside(native: T) -> Option<Self> {
        let event: Event = native.clone().unchecked_into();
        let current = event.target()?.dyn_into().ok()?;
        Some(Self { native, fired: Fired { event, current, stopped: Rc::default() } })
    }
}
impl<T> Ev<T> {
    pub fn native(&self) -> &T {
        &self.native
    }
    /// The element whose handler is running.
    pub fn current_target(&self) -> Element {
        self.fired.current.clone()
    }
    pub fn current<E: JsCast>(&self) -> E {
        self.fired.current.clone().unchecked_into()
    }
    /// The element it happened on.
    pub fn target_element(&self) -> Option<Element> {
        self.fired.event.target()?.dyn_into().ok()
    }
    /// `event.target.value` (or `currentTarget`'s) of an input, textarea or select.
    pub fn value(&self) -> String {
        dom::value(self.fired.event.target().as_ref().unwrap_or(&self.fired.current))
    }
    pub fn checked(&self) -> bool {
        dom::checked(self.fired.event.target().as_ref().unwrap_or(&self.fired.current))
    }
    pub fn prevent_default(&self) {
        self.fired.event.prevent_default();
    }
    pub fn stop_propagation(&self) {
        self.fired.stopped.set(true);
        self.fired.event.stop_propagation();
    }
    pub fn is_propagation_stopped(&self) -> bool {
        self.fired.stopped.get()
    }
    /// To give the event to another element's [`crate::Handler`].
    pub fn fired(&self) -> &Fired {
        &self.fired
    }
    /// The same event as another kind, such as a pointer event as a mouse event.
    pub fn cast<U: JsCast>(&self) -> Ev<U>
    where
        T: Clone + Into<JsValue>,
    {
        Ev { native: self.fired.event.clone().unchecked_into(), fired: self.fired.clone() }
    }
}

pub type AnyEvent = Ev<Event>;
pub type MouseEvent = Ev<web_sys::MouseEvent>;
pub type PointerEvent = Ev<web_sys::PointerEvent>;
pub type KeyboardEvent = Ev<web_sys::KeyboardEvent>;
pub type FocusEvent = Ev<web_sys::FocusEvent>;
pub type DragEvent = Ev<web_sys::DragEvent>;
pub type WheelEvent = Ev<web_sys::WheelEvent>;
pub type TouchEvent = Ev<web_sys::TouchEvent>;
pub type InputEvent = Ev<web_sys::InputEvent>;
pub type CompositionEvent = Ev<web_sys::CompositionEvent>;
pub type ClipboardEvent = Ev<web_sys::ClipboardEvent>;
pub type AnimationEvent = Ev<web_sys::AnimationEvent>;
pub type TransitionEvent = Ev<web_sys::TransitionEvent>;

/// Do not travel through the page (or React does not let them): listened to on the element itself.
fn is_direct(kind: &str) -> bool {
    matches!(
        kind,
        "load" | "error" | "scroll" | "scrollend" | "toggle" | "beforetoggle" | "cancel" | "close" | "invalid"
            | "abort" | "canplay" | "canplaythrough" | "durationchange" | "emptied" | "encrypted" | "ended"
            | "loadeddata" | "loadedmetadata" | "loadstart" | "pause" | "play" | "playing" | "progress"
            | "ratechange" | "resize" | "seeked" | "seeking" | "stalled" | "suspend" | "timeupdate"
            | "volumechange" | "waiting" | "enterpictureinpicture" | "leavepictureinpicture"
    )
}

/// After these React has the page up to date before the browser goes on.
pub(crate) fn is_discrete(kind: &str) -> bool {
    !matches!(
        kind,
        "drag" | "dragenter" | "dragexit" | "dragleave" | "dragover" | "mousemove" | "mouseout" | "mouseover"
            | "pointermove" | "pointerout" | "pointerover" | "scroll" | "touchmove" | "wheel" | "load"
            | "progress" | "timeupdate" | "animationstart" | "animationend" | "animationiteration"
            | "transitionend" | "transitionstart" | "transitionrun" | "transitioncancel" | "loadstart"
            | "canplay" | "canplaythrough" | "durationchange" | "loadeddata" | "loadedmetadata"
    )
}

thread_local! {
    static LISTENING: RefCell<Vec<Listening>> = const { RefCell::new(Vec::new()) };
    /// Other windows' pages into which something is drawn, with the number of portals.
    static ELSEWHERE: RefCell<Vec<(web_sys::HtmlElement, usize)>> = const { RefCell::new(Vec::new()) };
    static DIRECT: Closure<dyn Fn(Event)> = Closure::new(|event: Event| run(&event, || direct(&event)));
    /// Fields the user changed during this event.
    static RESTORE: RefCell<Vec<web_sys::EventTarget>> = const { RefCell::new(Vec::new()) };
    static DEPTH: Cell<u32> = const { Cell::new(0) };
}

/// One kind of event that is listened to, on every page we draw into.
struct Listening {
    kind: Str,
    capture: bool,
    run: Closure<dyn Fn(Event)>,
}
impl Listening {
    fn listen_on(&self, body: &web_sys::EventTarget) {
        // The three kinds the browser scrolls with are passive, as React's are.
        let passive = matches!(&*self.kind, "wheel" | "touchstart" | "touchmove");
        dom::listen(body, &self.kind, self.run.as_ref().unchecked_ref(), self.capture, passive);
    }
}

/// Where to listen for `into` if our own body does not hear it: the body of a popped out window or a frame, or `into`
/// itself where it stands beside our body.
fn body_elsewhere(into: &Element) -> Option<web_sys::HtmlElement> {
    if into.owner_document() != Some(dom::document()) {
        return into.owner_document()?.body();
    }
    let beside = into.is_connected() && !dom::body().contains(Some(into));
    beside.then(|| into.clone().unchecked_into())
}

/// A portal into `into` was made.
pub(crate) fn portal_opened(into: &Element) {
    let Some(body) = body_elsewhere(into) else { return };
    ELSEWHERE.with(|pages| {
        let mut pages = pages.borrow_mut();
        if let Some((_, portals)) = pages.iter_mut().find(|(known, _)| *known == body) {
            *portals += 1;
            return;
        }
        LISTENING.with(|all| all.borrow().iter().for_each(|one| one.listen_on(&body)));
        pages.push((body, 1));
    });
}

pub(crate) fn portal_closed(into: &Element) {
    ELSEWHERE.with(|pages| {
        let mut pages = pages.borrow_mut();
        // Not by the body of now: the window may have been closed or its page replaced.
        let document = into.owner_document();
        let ours = document == Some(dom::document());
        let is_of = |known: &web_sys::HtmlElement| {
            if ours { ***known == **into } else { known.owner_document() == document }
        };
        let Some(place) = pages.iter().position(|(known, _)| is_of(known)) else { return };
        pages[place].1 -= 1;
        if pages[place].1 > 0 {
            return;
        }
        let (body, _) = pages.swap_remove(place);
        LISTENING.with(|all| {
            for one in all.borrow().iter() {
                let run = one.run.as_ref().unchecked_ref();
                let _ = body.remove_event_listener_with_callback_and_bool(&one.kind, run, one.capture);
            }
        });
    });
}

/// Called when an element gets a handler named `on:kind` or `capture:kind`.
pub(crate) fn needed(element: &Element, name: &Str) {
    let (capture, kind) = match name.strip_prefix(ALSO).unwrap_or(name).split_once(':') {
        Some(("on", kind)) => (false, kind),
        Some((_, kind)) => (true, kind),
        None => return,
    };
    if is_direct(kind) && !capture {
        DIRECT.with(|listener| {
            // Adding the same listener again changes nothing.
            let _ = element.add_event_listener_with_callback(kind, listener.as_ref().unchecked_ref());
        });
        return;
    }
    match kind {
        "mouseenter" | "mouseleave" => {
            listen("mouseout", false);
            listen("mouseover", false);
        }
        "pointerenter" | "pointerleave" => {
            listen("pointerout", false);
            listen("pointerover", false);
        }
        "change" => listen_for_change(),
        kind => listen(kind, capture),
    }
}

/// React hands out `onChange` and `onChangeCapture` together, on the way out.
fn listen_for_change() {
    for kind in ["change", "input", "click"] {
        listen(kind, false);
    }
}

/// Called when an input or textarea is made.
pub(crate) fn field_made(element: &Element) {
    listen_for_change();
    if dom::is_text_input(element) || dom::is_tick(element) {
        dom::track(element);
    }
}

fn listen(kind: &str, capture: bool) {
    LISTENING.with(|all| {
        if all.borrow().iter().any(|one| one.capture == capture && &*one.kind == kind) {
            return;
        }
        let run = Closure::<dyn Fn(Event)>::new(move |event: Event| run(&event, || delegated(&event, capture)));
        let one = Listening { kind: kind.to_owned().into(), capture, run };
        one.listen_on(&dom::body());
        ELSEWHERE.with(|pages| pages.borrow().iter().for_each(|(body, _)| one.listen_on(body)));
        all.borrow_mut().push(one);
    });
}

/// Everything that handlers change is shown together, after the outermost event.
fn run(event: &Event, f: impl FnOnce()) {
    if !schedule::events_on() {
        return;
    }
    DEPTH.with(|depth| depth.set(depth.get() + 1));
    rx::batch(f);
    DEPTH.with(|depth| depth.set(depth.get() - 1));
    if DEPTH.with(Cell::get) == 0 {
        let kind = event.type_();
        // Caused by code that is still running (`focus()`, `click()`): the page changes when that is done, unless a
        // field has to get its value back now.
        let is_caused = rx::is_batching() && RESTORE.with_borrow(Vec::is_empty);
        if is_discrete(&kind) && !is_caused {
            schedule::flush_with_effects();
        }
        for target in RESTORE.with(RefCell::take) {
            restore_controlled(&target);
        }
    }
}

fn direct(event: &Event) {
    let Some(element) = event.current_target().and_then(|target| target.dyn_into::<Element>().ok()) else { return };
    let Some(instance) = instance::by_id(dom::owner(&element)) else { return };
    let fired = Fired { event: event.clone(), current: element, stopped: Rc::default() };
    if let Some(handler) = instance.handler(&format!("on:{}", event.type_())) {
        handler.call(&fired);
    }
}

fn delegated(event: &Event, capture: bool) {
    let kind = event.type_();
    let target = event.target();
    let start = target.as_ref().and_then(|target| instance::by_id(dom::owner(target)));
    if !capture {
        match kind.as_str() {
            "mouseout" | "mouseover" => enter_leave(event, &start, "mouseenter", "mouseleave"),
            "pointerout" | "pointerover" => enter_leave(event, &start, "pointerenter", "pointerleave"),
            _ => {}
        }
    }
    let Some(start) = start else { return };
    let phase = if capture { "capture" } else { "on" };
    if !(kind == "change" && target.as_ref().is_some_and(|target| dom::is_form_control(target))) {
        let mut path = collect(&start, &format!("{phase}:{kind}"), is_mouse(&kind));
        if capture {
            path.reverse();
        }
        hand_out(event, path);
    }
    // For React this is another event: stopping the click does not stop it.
    if let Some(target) = target.filter(|target| !capture && is_change(target, &kind)) {
        let mut path = collect(&start, "capture:change", false);
        path.reverse();
        path.extend(collect(&start, "on:change", false));
        RESTORE.with(|fields| fields.borrow_mut().push(target));
        hand_out(event, path);
    }
}

fn hand_out(event: &Event, path: Vec<(Element, Handler)>) {
    let stopped: Rc<Cell<bool>> = Rc::default();
    for (current, handler) in path {
        handler.call(&Fired { event: event.clone(), current, stopped: stopped.clone() });
        if stopped.get() {
            break;
        }
    }
}

fn is_mouse(kind: &str) -> bool {
    matches!(kind, "click" | "dblclick" | "mousedown" | "mousemove" | "mouseup")
}

/// The handlers with this name from here outwards. Disabled elements hear nothing of the mouse.
fn collect(start: &Rc<Instance>, name: &str, mouse: bool) -> Vec<(Element, Handler)> {
    let mut path = Vec::new();
    let mut at = Some(start.clone());
    while let Some(instance) = at {
        if let Some(element) = instance.element().filter(|_| !(mouse && instance.is_disabled())) {
            if let Some(handler) = instance.handler(name) {
                path.push((element.clone(), handler));
            }
        }
        at = instance.parent();
    }
    path
}

/// Is this the event at which React calls `onChange` for this field? Every
/// keystroke for text, the click for a box, the native event for the rest.
fn is_change(target: &web_sys::EventTarget, kind: &str) -> bool {
    if !matches!(kind, "input" | "change" | "click") || !dom::is_form_control(target) {
        return false;
    }
    if dom::is_text_input(target) {
        kind != "click" && dom::has_changed(target)
    } else if dom::is_tick(target) {
        kind == "click" && dom::has_changed(target)
    } else {
        kind == "change"
    }
}

/// An input whose `value`/`checked` is given shows what is given, whatever was typed.
fn restore_controlled(target: &web_sys::EventTarget) {
    if !dom::is_form_control(target) {
        return;
    }
    if let Some(instance) = instance::by_id(dom::owner(target)) {
        if instance.element().as_deref() == target.dyn_ref::<web_sys::Node>() {
            instance.restore_control();
        }
    }
}

/// Inside the body, where everything is drawn by us; an element without handlers has no instance to find.
fn is_on_page(target: &web_sys::EventTarget) -> bool {
    let body = |node: &web_sys::Node| node.owner_document().and_then(|page| page.body());
    let node = target.dyn_ref::<web_sys::Node>();
    node.is_some_and(|node| body(node).is_some_and(|body| !body.is_same_node(Some(node)) && body.contains(Some(node))))
}

fn enter_leave(event: &Event, target: &Option<Rc<Instance>>, enter: &str, leave: &str) {
    let out = event.type_().ends_with("out");
    let related = event.unchecked_ref::<web_sys::MouseEvent>().related_target();
    let other = related.as_ref().and_then(|related| instance::by_id(dom::owner(related)));
    let (from, to) = if out {
        (target.clone(), other)
    } else if other.is_none() && !related.as_ref().is_some_and(is_on_page) {
        // Came from outside of what we draw; the other case was handled at "out", or never when what was there
        // is gone: then nobody hears of it, as in React.
        (None, target.clone())
    } else {
        return;
    };
    let line = |start: Option<Rc<Instance>>| {
        std::iter::successors(start, |instance| instance.parent()).collect::<Vec<_>>()
    };
    let (from, to) = (line(from), line(to));
    let shared = from.iter().rev().zip(to.iter().rev()).take_while(|(a, b)| Rc::ptr_eq(a, b)).count();
    let tell = |instance: &Rc<Instance>, name: &str| {
        if let (Some(element), Some(handler)) = (instance.element(), instance.handler(name)) {
            if !(enter == "mouseenter" && instance.is_disabled()) {
                handler.call(&Fired { event: event.clone(), current: element, stopped: Rc::default() });
            }
        }
    };
    for instance in &from[..from.len() - shared] {
        tell(instance, &format!("on:{leave}"));
    }
    for instance in to[..to.len() - shared].iter().rev() {
        tell(instance, &format!("on:{enter}"));
    }
}
