// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalUtils.ts (scrollIntoViewIfNeeded) and @lexical/utils src/getScrollParent.ts

//! Keeps the caret in sight.

use super::dom;
use view::dom::{body, document, window};
use wasm_bindgen::JsCast;
use web_sys::{CssStyleDeclaration, DomRect, Element, HtmlElement, Node, Range};

/// A collapsed range has no size next to some texts; then the letter beside it is measured.
pub fn caret_rect(range: &Range) -> DomRect {
    let rect = range.get_bounding_client_rect();
    let Ok(start) = range.start_container() else { return rect };
    let has_text = dom::as_text(&start).is_some_and(|text| text.length() > 0);
    if !range.collapsed() || rect.width() != 0.0 || rect.height() != 0.0 || !has_text {
        return rect;
    }
    let letter = range.clone_range();
    let _ = match range.start_offset().unwrap_or(0) {
        0 => letter.set_end(&start, 1),
        offset => letter.set_start(&start, offset - 1),
    };
    letter.get_bounding_client_rect()
}

pub fn rect_of(node: &Node) -> Option<DomRect> {
    if let Some(element) = dom::as_html(node) {
        return Some(element.get_bounding_client_rect());
    }
    let range = document().create_range().ok()?;
    range.select_node(node).ok()?;
    Some(range.get_bounding_client_rect())
}

fn style_of(element: &Element) -> Option<CssStyleDeclaration> {
    window().get_computed_style(element).ok().flatten()
}
fn value(style: &CssStyleDeclaration, name: &str) -> String {
    style.get_property_value(name).unwrap_or_default()
}
fn padding(style: &CssStyleDeclaration, name: &str, size: i32) -> f64 {
    let value = value(style, name);
    let end = value.find(|c: char| !matches!(c, '0'..='9' | '.' | '-' | 'e')).unwrap_or(value.len());
    let number: f64 = value[..end].parse().unwrap_or(0.0);
    if value.ends_with('%') {
        number / 100.0 * size as f64
    } else {
        number
    }
}
fn scrolls(style: &CssStyleDeclaration, name: &str) -> bool {
    matches!(value(style, name).as_str(), "auto" | "scroll")
}

/// Scrolls sideways; returns how far things moved.
fn sideways(element: &Element, left: f64, right: f64) -> f64 {
    let width = element.client_width();
    let most = element.scroll_width() - width;
    let Some(style) = style_of(element).filter(|style| most > 0 && scrolls(style, "overflow-x")) else { return 0.0 };
    let rect = element.get_bounding_client_rect();
    let full = element.dyn_ref::<HtmlElement>().map_or(0, |element| element.offset_width()) as f64;
    let scale = if full > 0.0 && (rect.width() - full).abs() > 1.0 { rect.width() / full } else { 1.0 };
    let is_rtl = value(&style, "direction") == "rtl";
    let port = rect.left() + element.client_left() as f64 * scale;
    let view_left = port + padding(&style, "scroll-padding-left", width) * scale;
    let view_right = port + (width as f64 - padding(&style, "scroll-padding-right", width)) * scale;
    let (mut from, mut to) = (left, right.max(left + 1.0));
    if to - from > view_right - view_left {
        if is_rtl {
            from = to - 1.0;
        } else {
            to = from + 1.0;
        }
    }
    let off = if from < view_left {
        from - view_left
    } else if to > view_right {
        to - view_right
    } else {
        return 0.0;
    };
    let now = element.scroll_left();
    let exact = now as f64 + off / scale;
    let target = if off > 0.0 { exact.ceil() } else { exact.floor() } as i32;
    let mut next = if is_rtl { target.clamp(-most, 0) } else { target.clamp(0, most) };
    let start = now as f64 * scale;
    if next.abs() < now.abs() && from + start >= view_left && to + start <= view_right {
        next = 0;
    }
    if next == now {
        return 0.0;
    }
    element.set_scroll_left(next);
    (element.scroll_left() - now) as f64 * scale
}

/// The element around this one that scrolls.
pub fn scroll_parent(element: &HtmlElement) -> HtmlElement {
    let position = |element: &Element| style_of(element).map_or_else(String::new, |style| value(&style, "position"));
    let own = position(element);
    let mut at = if own == "fixed" { None } else { element.parent_element() };
    while let Some(parent) = at {
        let is_skipped = own == "absolute" && position(&parent) == "static";
        let style = style_of(&parent).filter(|_| !is_skipped);
        if style.is_some_and(|style| scrolls(&style, "overflow-x") || scrolls(&style, "overflow-y")) {
            return parent.unchecked_into();
        }
        at = parent.parent_element();
    }
    body()
}

pub fn into_view(rect: &DomRect, root: &HtmlElement, node: &Node) {
    let root_rect = root.get_bounding_client_rect();
    if rect.bottom() < root_rect.top() {
        return;
    }
    let root: &Element = root;
    if rect.height() > 0.0 {
        let (mut left, mut right) = (rect.left(), rect.right());
        let own = dom::as_html(node).map(|element| element.clone().into());
        let mut scroller: Option<Element> = own.or_else(|| node.parent_element());
        while let Some(element) = scroller.filter(|element| root.contains(Some(element))) {
            let moved = sideways(&element, left, right);
            left -= moved;
            right -= moved;
            scroller = if element == *root { None } else { element.parent_element() };
        }
    }
    let (mut top, mut bottom) = (rect.top(), rect.bottom());
    let body: Element = body().into();
    let mut at = Some(root.clone());
    while let Some(element) = at {
        let is_body = element == body;
        let (mut view_top, mut view_bottom);
        if is_body {
            let height = window().inner_height().ok().and_then(|height| height.as_f64()).unwrap_or(0.0);
            (view_top, view_bottom) = (0.0, height);
            if let Some(style) = document().document_element().and_then(|element| style_of(&element)) {
                view_top += padding(&style, "scroll-padding-top", 0);
                view_bottom -= padding(&style, "scroll-padding-bottom", 0);
            }
        } else {
            let rect = if element == *root { root_rect.clone() } else { element.get_bounding_client_rect() };
            (view_top, view_bottom) = (rect.top(), rect.bottom());
            let height = element.client_height();
            if element.scroll_height() > height {
                if let Some(style) = style_of(&element).filter(|style| scrolls(style, "overflow-y")) {
                    view_top += padding(&style, "scroll-padding-top", height);
                    view_bottom -= padding(&style, "scroll-padding-bottom", height);
                }
            }
        }
        let off = if top < view_top {
            top - view_top
        } else if bottom > view_bottom {
            bottom - view_bottom
        } else {
            0.0
        };
        if off != 0.0 {
            if is_body {
                window().scroll_by_with_x_and_y(0.0, off);
            } else {
                let before = element.scroll_top();
                dom::add_scroll_top(&element, off);
                let moved = (element.scroll_top() - before) as f64;
                top -= moved;
                bottom -= moved;
            }
        }
        if is_body {
            break;
        }
        at = element.parent_element();
    }
}
