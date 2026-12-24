// SPDX-License-Identifier: AGPL-3.0-or-later
// After @floating-ui/utils/dom
//
// Elements may belong to another window, whose `Element` is another class:
// kinds are told by the node itself, never by `instanceof` (`dyn_ref`).

use super::geometry::{Coords, Rect};
use std::rc::Rc;
use view::prelude::*;
use wasm_bindgen::prelude::wasm_bindgen;
use view::web::{CssStyleDeclaration, Document, Element, EventTarget, NodeList, Window};

#[wasm_bindgen]
extern "C" {
    /// `scrollLeft` as it is: `web_sys` cuts off what is behind the point.
    pub(crate) type Exact;
    #[wasm_bindgen(method, getter, js_name = scrollLeft)]
    fn scroll_left(this: &Exact) -> f64;
    #[wasm_bindgen(method, getter, js_name = scrollTop)]
    fn scroll_top(this: &Exact) -> f64;

    pub(crate) type VisualViewport;
    #[wasm_bindgen(method, getter, js_name = assignedSlot)]
    fn assigned_slot(this: &Exact) -> Option<Element>;
    #[wasm_bindgen(method, getter, js_name = visualViewport)]
    fn visual_viewport(this: &Exact) -> Option<VisualViewport>;
    #[wasm_bindgen(method, getter, js_name = offsetLeft)]
    pub(crate) fn offset_left(this: &VisualViewport) -> f64;
    #[wasm_bindgen(method, getter, js_name = offsetTop)]
    pub(crate) fn offset_top(this: &VisualViewport) -> f64;
    #[wasm_bindgen(method, getter)]
    pub(crate) fn width(this: &VisualViewport) -> f64;
    #[wasm_bindgen(method, getter)]
    pub(crate) fn height(this: &VisualViewport) -> f64;
}

/// Beside what something is placed: an element, or a place that is worked out each time.
#[derive(Clone)]
pub enum Reference {
    Element(Element),
    Virtual(VirtualElement),
}

/// A place without an element, such as the caret or a spot in a list that is not drawn.
#[derive(Clone)]
pub struct VirtualElement {
    pub rect: Rc<dyn Fn() -> Rect>,
    /// The element it belongs to: whose scrolling moves it.
    pub context: Option<Element>,
}
impl VirtualElement {
    pub fn new(context: Option<&Element>, rect: impl Fn() -> Rect + 'static) -> Self {
        Self { rect: Rc::new(rect), context: context.cloned() }
    }
}

impl Reference {
    pub fn rect(&self) -> Rect {
        match self {
            Reference::Element(element) => element.get_bounding_client_rect().into(),
            Reference::Virtual(place) => (place.rect)(),
        }
    }
    /// The element itself, or the one a place belongs to.
    pub fn element(&self) -> Option<&Element> {
        match self {
            Reference::Element(element) => Some(element),
            Reference::Virtual(place) => place.context.as_ref(),
        }
    }
}
impl PartialEq for Reference {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Reference::Element(a), Reference::Element(b)) => a == b,
            (Reference::Virtual(a), Reference::Virtual(b)) => Rc::ptr_eq(&a.rect, &b.rect) && a.context == b.context,
            _ => false,
        }
    }
}
impl<T: AsRef<Element>> From<&T> for Reference {
    fn from(element: &T) -> Self {
        Reference::Element(element.as_ref().clone())
    }
}
impl From<VirtualElement> for Reference {
    fn from(place: VirtualElement) -> Self {
        Reference::Virtual(place)
    }
}

/// What something is placed in.
#[derive(Clone, PartialEq)]
pub enum OffsetParent {
    Element(Element),
    Window(Window),
}

pub(crate) fn document_of(node: &web::Node) -> Document {
    node.owner_document().unwrap_or_else(dom::document)
}
pub(crate) fn window_of(node: &web::Node) -> Window {
    document_of(node).default_view().unwrap_or_else(dom::window)
}
pub(crate) fn root_of(document: &Document) -> Option<Element> {
    document.document_element()
}
pub(crate) fn visual_viewport_of(window: &Window) -> Option<VisualViewport> {
    window.unchecked_ref::<Exact>().visual_viewport()
}
pub(crate) fn as_element(node: &web::Node) -> Option<&Element> {
    (node.node_type() == web::Node::ELEMENT_NODE).then(|| node.unchecked_ref())
}
pub(crate) fn as_html(element: &Element) -> Option<&HtmlElement> {
    (element.namespace_uri().as_deref() == Some("http://www.w3.org/1999/xhtml")).then(|| element.unchecked_ref())
}
fn as_shadow_root(node: &web::Node) -> Option<&web::ShadowRoot> {
    (node.node_type() == web::Node::DOCUMENT_FRAGMENT_NODE).then(|| node.unchecked_ref::<web::ShadowRoot>())
        .filter(|root| js_sys::Reflect::get(root, &"host".into()).is_ok_and(|host| host.is_object()))
}
pub(crate) fn is_named(element: &Element, names: &[&str]) -> bool {
    names.contains(&element.local_name().as_str())
}
fn is_last_name(name: &str) -> bool {
    matches!(name, "html" | "body" | "#document" | "HTML" | "BODY")
}
pub(crate) fn is_last(node: &web::Node) -> bool {
    is_last_name(&node.node_name())
}

/// The computed style of an element.
#[derive(Clone)]
pub(crate) struct Css(Option<CssStyleDeclaration>);
impl Css {
    pub fn of(element: &Element) -> Self {
        Self(window_of(element).get_computed_style(element).ok().flatten())
    }
    pub fn get(&self, name: &str) -> String {
        self.0.as_ref().and_then(|css| css.get_property_value(name).ok()).unwrap_or_default()
    }
    pub fn is(&self, name: &str, value: &str) -> bool {
        self.get(name) == value
    }
    /// `parseFloat`; 0 where there is no number.
    pub fn number(&self, name: &str) -> f64 {
        Some(js_sys::parse_float(&self.get(name))).filter(|number| !number.is_nan()).unwrap_or(0.0)
    }
}

pub(crate) fn is_overflow_element(element: &Element) -> bool {
    let css = Css::of(element);
    let overflow = [css.get("overflow"), css.get("overflow-y"), css.get("overflow-x")].concat();
    ["auto", "scroll", "overlay", "hidden", "clip"].iter().any(|kind| overflow.contains(kind))
        && !matches!(css.get("display").as_str(), "inline" | "contents")
}

pub(crate) fn is_top_layer(element: &Element) -> bool {
    element.matches(":popover-open").unwrap_or(false) || element.matches(":modal").unwrap_or(false)
}

pub(crate) fn is_containing_block(css: &Css) -> bool {
    let is_set = |name: &str| !matches!(css.get(name).as_str(), "" | "none");
    ["transform", "translate", "scale", "rotate", "perspective", "backdrop-filter", "filter"].iter().any(|name| is_set(name))
        || contains_any(&css.get("will-change"), &["transform", "translate", "scale", "rotate", "perspective", "filter"])
        || contains_any(&css.get("contain"), &["paint", "layout", "strict", "content"])
}
fn contains_any(text: &str, parts: &[&str]) -> bool {
    parts.iter().any(|part| text.contains(part))
}

pub(crate) fn containing_block(element: &Element) -> Option<Element> {
    let mut node = parent_node(element);
    while let Some(current) = as_element(&node).filter(|current| as_html(current).is_some() && !is_last(current)) {
        if is_containing_block(&Css::of(current)) {
            return Some(current.clone());
        } else if is_top_layer(current) {
            return None;
        }
        node = parent_node(current);
    }
    None
}

/// The parent, also out of a slot or shadow root; at the top the document, then its root for ever.
pub(crate) fn parent_node(node: &web::Node) -> web::Node {
    if node.node_name().eq_ignore_ascii_case("html") {
        return node.clone();
    }
    let slot = as_element(node).and_then(|element| element.unchecked_ref::<Exact>().assigned_slot()).map(web::Node::from);
    let result = slot
        .or_else(|| node.parent_node())
        .or_else(|| as_shadow_root(node).map(|root| root.host().into()))
        .or_else(|| root_of(&document_of(node)).map(Into::into));
    let Some(result) = result else { return node.clone() };
    match as_shadow_root(&result) {
        Some(root) => root.host().into(),
        None => result,
    }
}

pub(crate) fn scroll_of(element: &Element) -> Coords {
    let exact = element.unchecked_ref::<Exact>();
    Coords { x: exact.scroll_left(), y: exact.scroll_top() }
}
pub(crate) fn window_scroll(window: &Window) -> Coords {
    Coords { x: window.scroll_x().unwrap_or(0.0), y: window.scroll_y().unwrap_or(0.0) }
}

fn nearest_overflow_ancestor(node: &web::Node) -> Element {
    let mut at = node.clone();
    loop {
        let parent = parent_node(&at);
        if !is_last(&parent) {
            if let Some(element) = as_element(&parent) {
                if as_html(element).is_some() && is_overflow_element(element) {
                    return element.clone();
                }
            }
            at = parent;
            continue;
        }
        let body = at.owner_document().and_then(|document| document.body()).unwrap_or_else(dom::body);
        return body.into();
    }
}

/// The frame a window stands in, if it is one of ours.
pub(crate) fn frame_of(window: &Window) -> Option<Element> {
    window.parent().ok().flatten()?;
    window.frame_element().ok().flatten()
}

/// Everything whose scrolling or resizing moves the node, and the window.
pub(crate) fn overflow_ancestors(node: &web::Node) -> Vec<EventTarget> {
    let mut list = Vec::new();
    let mut at = node.clone();
    loop {
        let ancestor = nearest_overflow_ancestor(&at);
        let body = at.owner_document().and_then(|document| document.body());
        if body.as_deref() != Some(&ancestor) {
            list.push(ancestor.clone().into());
            at = ancestor.into();
            continue;
        }
        let window = window_of(&ancestor);
        list.push(window.clone().into());
        if let Some(viewport) = visual_viewport_of(&window) {
            list.push(JsValue::from(viewport).unchecked_into());
        }
        if is_overflow_element(&ancestor) {
            list.push(ancestor.into());
        }
        match frame_of(&window) {
            Some(frame) => at = frame.into(),
            None => return list,
        }
    }
}

/// Only elements of this document that can scroll or clip, without the body.
pub(crate) fn overflow_elements(element: &Element) -> Vec<Element> {
    let mut list = Vec::new();
    let mut at = element.clone();
    let body = document_of(element).body();
    loop {
        at = nearest_overflow_ancestor(&at);
        if body.as_deref() == Some(&at) || is_last(&at) {
            return list;
        }
        list.push(at.clone());
    }
}

/// Also for a child inside a shadow root.
pub(crate) fn contains(parent: Option<&Element>, child: Option<&web::Node>) -> bool {
    let (Some(parent), Some(child)) = (parent, child) else { return false };
    if parent.contains(Some(child)) {
        return true;
    }
    if as_shadow_root(&child.get_root_node()).is_none() {
        return false;
    }
    let mut next = Some(child.clone());
    while let Some(node) = next {
        if node == **parent {
            return true;
        }
        next = node.parent_node().or_else(|| as_shadow_root(&node).map(|root| root.host().into()));
    }
    false
}

/// What `querySelectorAll` found, as a list.
pub(crate) fn listed(found: Result<NodeList, JsValue>) -> Vec<Element> {
    let Ok(found) = found else { return Vec::new() };
    (0..found.length()).filter_map(|n| found.item(n)).map(JsCast::unchecked_into).collect()
}
