// SPDX-License-Identifier: AGPL-3.0-or-later
// After @floating-ui/dom: how the page is measured

use super::elements::*;
use super::geometry::{round, Coords, Rect};
use super::Strategy;
use std::cell::RefCell;
use view::prelude::*;
use view::web::{Element, Window};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = CSS, js_name = supports)]
    fn css_supports(name: &str, value: &str) -> bool;
}

pub(crate) fn is_webkit() -> bool {
    thread_local! {
        static IS: bool = css_supports("-webkit-backdrop-filter", "none");
    }
    IS.with(|is| *is)
}

/// Width and height without transforms, and whether they had to be rounded.
fn css_dimensions(element: &Element) -> (f64, f64, bool) {
    let css = Css::of(element);
    let (width, height) = (css.number("width"), css.number("height"));
    let Some(html) = as_html(element) else { return (width, height, false) };
    let (offset_width, offset_height) = (f64::from(html.offset_width()), f64::from(html.offset_height()));
    if round(width) != offset_width || round(height) != offset_height {
        (offset_width, offset_height, true)
    } else {
        (width, height, false)
    }
}

/// `getCssDimensions`: fractions of a pixel stay, and transforms do not count.
pub fn dimensions(element: &Element) -> (f64, f64) {
    let (width, height, _) = css_dimensions(element);
    (width, height)
}

/// How much larger transforms draw the element.
pub(crate) fn scale_of(element: &Element) -> Coords {
    if as_html(element).is_none() {
        return Coords::ONE;
    }
    let rect = element.get_bounding_client_rect();
    let (width, height, rounded) = css_dimensions(element);
    let part = |drawn: f64, real: f64| {
        let scale = if rounded { round(drawn) } else { drawn } / real;
        if scale == 0.0 || !scale.is_finite() { 1.0 } else { scale }
    };
    Coords { x: part(rect.width(), width), y: part(rect.height(), height) }
}

fn visual_offsets(window: &Window) -> Coords {
    match visual_viewport_of(window).filter(|_| is_webkit()) {
        Some(viewport) => Coords { x: viewport.offset_left(), y: viewport.offset_top() },
        None => Coords::ZERO,
    }
}

/// Where the reference is seen from the offset parent's window, in the parent's own size.
fn rect_seen_from(reference: &Reference, fixed: bool, parent: &OffsetParent) -> Rect {
    let rect = reference.rect();
    let element = reference.element();
    let scale = match parent {
        OffsetParent::Element(parent) => scale_of(parent),
        OffsetParent::Window(_) => Coords::ONE,
    };
    let window = element.map(|element| window_of(element));
    let offsets = match (parent, &window) {
        (OffsetParent::Window(parent), Some(window)) if fixed && parent == window => visual_offsets(window),
        _ => Coords::ZERO,
    };
    let mut seen = Rect {
        x: (rect.x + offsets.x) / scale.x,
        y: (rect.y + offsets.y) / scale.y,
        width: rect.width / scale.x,
        height: rect.height / scale.y,
    };
    let Some(window) = window else { return seen };
    let parent_window = match parent {
        OffsetParent::Element(parent) => window_of(parent),
        OffsetParent::Window(window) => window.clone(),
    };
    let mut at = window;
    while at != parent_window {
        let Some(frame) = frame_of(&at) else { break };
        let (scale, rect, css) = (scale_of(&frame), frame.get_bounding_client_rect(), Css::of(&frame));
        seen = Rect {
            x: seen.x * scale.x + rect.left() + (f64::from(frame.client_left()) + css.number("padding-left")) * scale.x,
            y: seen.y * scale.y + rect.top() + (f64::from(frame.client_top()) + css.number("padding-top")) * scale.y,
            width: seen.width * scale.x,
            height: seen.height * scale.y,
        };
        at = window_of(&frame);
    }
    seen
}

fn window_scrollbar_x(root: &Element) -> f64 {
    root.get_bounding_client_rect().left() + scroll_of(root).x
}

fn html_offset(root: &Element, scroll: Coords) -> Coords {
    let rect = root.get_bounding_client_rect();
    Coords { x: rect.left() + scroll.x - (rect.left() + scroll_of(root).x), y: rect.top() + scroll.y }
}

/// The html element something is placed in, and the root of that document.
fn parts(parent: &OffsetParent) -> (Option<&Element>, Option<Element>) {
    match parent {
        OffsetParent::Element(element) => (Some(element).filter(|element| as_html(element).is_some()), root_of(&document_of(element))),
        OffsetParent::Window(window) => (None, window.document().as_ref().and_then(root_of)),
    }
}

/// How far the inside of the offset parent is scrolled, where that counts.
fn parent_scroll(parent: &OffsetParent, root: Option<&Element>) -> Coords {
    match parent {
        OffsetParent::Element(element) if !is_named(element, &["body"]) || root.is_some_and(is_overflow_element) => scroll_of(element),
        OffsetParent::Element(_) => Coords::ZERO,
        OffsetParent::Window(window) => window_scroll(window),
    }
}

/// From places inside the offset parent to places in the window.
pub(crate) fn to_viewport(floating: &Element, rect: Rect, parent: &OffsetParent, strategy: Strategy) -> Rect {
    let fixed = strategy == Strategy::Fixed;
    let (html, root) = parts(parent);
    if matches!((parent, &root), (OffsetParent::Element(parent), Some(root)) if parent == root) || (fixed && is_top_layer(floating)) {
        return rect;
    }
    let mut scroll = Coords::ZERO;
    let (mut scale, mut offsets) = (Coords::ONE, Coords::ZERO);
    if html.is_some() || !fixed {
        scroll = parent_scroll(parent, root.as_ref());
        if let Some(html) = html {
            let rect = html.get_bounding_client_rect();
            scale = scale_of(html);
            offsets = Coords { x: rect.left() + f64::from(html.client_left()), y: rect.top() + f64::from(html.client_top()) };
        }
    }
    let page = match &root {
        Some(root) if html.is_none() && !fixed => html_offset(root, scroll),
        _ => Coords::ZERO,
    };
    Rect {
        width: rect.width * scale.x,
        height: rect.height * scale.y,
        x: rect.x * scale.x - scroll.x * scale.x + offsets.x + page.x,
        y: rect.y * scale.y - scroll.y * scale.y + offsets.y + page.y,
    }
}

/// Where the reference is inside the offset parent.
pub(crate) fn rect_in_parent(reference: &Reference, parent: &OffsetParent, strategy: Strategy) -> Rect {
    let fixed = strategy == Strategy::Fixed;
    let (html, root) = parts(parent);
    let rect = rect_seen_from(reference, fixed, parent);
    let (mut scroll, mut offsets) = (Coords::ZERO, Coords::ZERO);
    if html.is_some() || !fixed {
        scroll = parent_scroll(parent, root.as_ref());
        if let Some(html) = html {
            let rect = rect_seen_from(&Reference::Element(html.clone()), fixed, parent);
            offsets = Coords { x: rect.x + f64::from(html.client_left()), y: rect.y + f64::from(html.client_top()) };
        }
    }
    let mut page = Coords::ZERO;
    if let (None, Some(root)) = (html, &root) {
        // The scrollbar of the page may stand on the left.
        offsets.x = window_scrollbar_x(root);
        if !fixed {
            page = html_offset(root, scroll);
        }
    }
    Rect { x: rect.x + scroll.x - offsets.x - page.x, y: rect.y + scroll.y - offsets.y - page.y, ..rect }
}

fn is_static(element: &Element) -> bool {
    Css::of(element).is("position", "static")
}

fn true_offset_parent(element: &Element) -> Option<Element> {
    let html = as_html(element)?;
    if Css::of(element).is("position", "fixed") {
        return None;
    }
    html.offset_parent()
}

/// What `position: absolute` or `fixed` counts from.
pub(crate) fn offset_parent(element: &Element) -> OffsetParent {
    let window = window_of(element);
    if is_top_layer(element) {
        return OffsetParent::Window(window);
    }
    if as_html(element).is_none() {
        let mut parent = parent_node(element);
        while !is_last(&parent) {
            if let Some(found) = as_element(&parent).filter(|parent| !is_static(parent)) {
                return OffsetParent::Element(found.clone());
            }
            parent = parent_node(&parent);
        }
        return OffsetParent::Window(window);
    }
    let mut parent = true_offset_parent(element);
    while let Some(table) = parent.as_ref().filter(|parent| is_named(parent, &["table", "td", "th"]) && is_static(parent)) {
        parent = true_offset_parent(table);
    }
    match parent {
        Some(parent) if is_last(&parent) && is_static(&parent) && !is_containing_block(&Css::of(&parent)) => OffsetParent::Window(window),
        Some(parent) => OffsetParent::Element(parent),
        None => containing_block(element).map_or(OffsetParent::Window(window), OffsetParent::Element),
    }
}

pub(crate) fn is_rtl(element: &Element) -> bool {
    Css::of(element).is("direction", "rtl")
}

/// The window or page beyond which nothing is seen.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum RootBoundary {
    /// What the user sees, also when zoomed in with two fingers.
    #[default]
    Viewport,
    LayoutViewport,
    /// The whole page.
    Document,
    Rect(Rect),
}

/// What may cut the floating thing off, besides the window.
#[derive(Clone, PartialEq, Default)]
pub enum Boundary {
    #[default]
    ClippingAncestors,
    Elements(Vec<Element>),
    Rect(Rect),
}
impl<T: AsRef<Element>> From<&T> for Boundary {
    fn from(element: &T) -> Self {
        Boundary::Elements(vec![element.as_ref().clone()])
    }
}

const SCROLLBAR_MAX: f64 = 25.0;

fn viewport_rect(element: &Element, strategy: Strategy, layout: bool) -> Rect {
    let window = window_of(element);
    let document = document_of(element);
    let Some(root) = root_of(&document) else { return Rect::default() };
    let mut rect = Rect::new(0.0, 0.0, f64::from(root.client_width()), f64::from(root.client_height()));
    if let Some(viewport) = visual_viewport_of(&window) {
        let from_layout = !is_webkit() || strategy == Strategy::Fixed;
        let offset = Coords { x: viewport.offset_left(), y: viewport.offset_top() };
        if layout {
            if !from_layout {
                (rect.x, rect.y) = (-offset.x, -offset.y);
            }
        } else {
            (rect.width, rect.height) = (viewport.width(), viewport.height());
            if from_layout {
                (rect.x, rect.y) = (offset.x, offset.y);
            }
        }
    }
    if window_scrollbar_x(&root) <= 0.0 {
        if let Some(body) = document.body() {
            let margin = if document.compat_mode() == "CSS1Compat" {
                let css = Css::of(&body);
                css.number("margin-left") + css.number("margin-right")
            } else {
                0.0
            };
            let reserved = (f64::from(root.client_width()) - f64::from(body.client_width()) - margin).abs();
            let both = Css::of(&root).is("scrollbar-gutter", "stable both-edges");
            let gutter = if both { reserved / 2.0 } else { reserved };
            if gutter <= SCROLLBAR_MAX {
                rect.width -= gutter;
            }
        }
    }
    rect
}

fn document_rect(element: &Element) -> Rect {
    let document = document_of(element);
    let (Some(root), Some(body)) = (root_of(&document), document.body()) else { return Rect::default() };
    let scroll = scroll_of(&root);
    let most = |sizes: [i32; 4]| f64::from(sizes.into_iter().max().unwrap_or(0));
    let width = most([root.scroll_width(), root.client_width(), body.scroll_width(), body.client_width()]);
    let height = most([root.scroll_height(), root.client_height(), body.scroll_height(), body.client_height()]);
    let mut x = -scroll.x + window_scrollbar_x(&root);
    if is_rtl(&body) {
        x += f64::from(root.client_width().max(body.client_width())) - width;
    }
    Rect { x, y: -scroll.y, width, height }
}

/// The inside of an element without its scrollbars.
fn inner_rect(element: &Element) -> Rect {
    let (rect, scale) = (element.get_bounding_client_rect(), scale_of(element));
    // The scale is taken out and put in again, as in the source: the border counts unscaled between them.
    Rect {
        x: (rect.left() / scale.x + f64::from(element.client_left())) * scale.x,
        y: (rect.top() / scale.y + f64::from(element.client_top())) * scale.y,
        width: f64::from(element.client_width()) * scale.x,
        height: f64::from(element.client_height()) * scale.y,
    }
}

/// The elements that clip something, remembered while one place is worked out.
#[derive(Default)]
pub(crate) struct ClippingCache(RefCell<Vec<(Element, Vec<Element>)>>);

fn clipping_ancestors(element: &Element, cache: &ClippingCache) -> Vec<Element> {
    if let Some((_, known)) = cache.0.borrow().iter().find(|(known, _)| known == element) {
        return known.clone();
    }
    let mut result = overflow_elements(element);
    let fixed = Css::of(element).is("position", "fixed");
    let mut last_position = fixed.then(|| "fixed".to_owned());
    let mut node: web::Node = if fixed { parent_node(element) } else { element.clone().into() };
    while let Some(current) = as_element(&node).filter(|current| !is_last(current)).cloned() {
        let css = Css::of(&current);
        let position = css.get("position");
        // Something fixed or absolute is not clipped by what lies between it and what it is placed in.
        let dropped = !is_containing_block(&css)
            && match last_position.as_deref() {
                Some("fixed") => true,
                Some("absolute") => position == "static",
                _ => false,
            };
        if dropped {
            result.retain(|ancestor| *ancestor != current);
        } else {
            last_position = Some(position);
        }
        node = parent_node(&current);
    }
    cache.0.borrow_mut().push((element.clone(), result.clone()));
    result
}

/// The area in which the element can be seen.
pub(crate) fn clipping_rect(
    element: &Element,
    boundary: &Boundary,
    root: RootBoundary,
    strategy: Strategy,
    cache: &ClippingCache,
) -> Rect {
    let free = |rect: Rect| {
        let offsets = visual_offsets(&window_of(element));
        Rect { x: rect.x - offsets.x, y: rect.y - offsets.y, ..rect }
    };
    let mut rects: Vec<Rect> = match boundary {
        Boundary::ClippingAncestors if is_top_layer(element) => Vec::new(),
        Boundary::ClippingAncestors => clipping_ancestors(element, cache).iter().map(inner_rect).collect(),
        Boundary::Elements(elements) => elements.iter().map(inner_rect).collect(),
        Boundary::Rect(rect) => vec![free(*rect)],
    };
    rects.push(match root {
        RootBoundary::Viewport => viewport_rect(element, strategy, false),
        RootBoundary::LayoutViewport => viewport_rect(element, strategy, true),
        RootBoundary::Document => document_rect(element),
        RootBoundary::Rect(rect) => free(rect),
    });
    let edge = |side: fn(&Rect) -> f64, pick: fn(f64, f64) -> f64| rects.iter().map(side).reduce(pick).unwrap_or(0.0);
    let (left, top) = (edge(Rect::left, f64::max), edge(Rect::top, f64::max));
    let (right, bottom) = (edge(Rect::right, f64::min), edge(Rect::bottom, f64::min));
    Rect { x: left, y: top, width: right - left, height: bottom - top }
}

/// Where the reference is inside `parent`, and how large the floating thing is.
pub(crate) fn element_rects(reference: &Reference, floating: &Element, strategy: Strategy) -> super::Rects {
    let (width, height) = dimensions(floating);
    super::Rects {
        reference: rect_in_parent(reference, &offset_parent(floating), strategy),
        floating: Rect::new(0.0, 0.0, width, height),
    }
}
