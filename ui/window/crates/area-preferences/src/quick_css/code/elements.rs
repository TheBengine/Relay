// SPDX-License-Identifier: AGPL-3.0-or-later

//! Making the editor's elements.

use view::prelude::*;
use view::web::{Document, DomRect, Element, Node as DomNode};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}
impl Rect {
    pub(super) fn of(rect: &DomRect) -> Self {
        Self { left: rect.left(), right: rect.right(), top: rect.top(), bottom: rect.bottom() }
    }
    pub fn of_element(element: &Element) -> Self {
        Self::of(&element.get_bounding_client_rect())
    }
    pub(super) fn at(self, x: f64) -> Self {
        Self { left: x, right: x, ..self }
    }
    pub fn middle(self) -> f64 {
        (self.top + self.bottom) / 2.0
    }
}

pub fn element(document: &Document, tag: &str, class: &str) -> HtmlElement {
    let element: HtmlElement = document.create_element(tag).expect("the name of an element").unchecked_into();
    if !class.is_empty() {
        element.set_class_name(class);
    }
    element
}
pub fn text_element(document: &Document, tag: &str, class: &str, text: &str) -> HtmlElement {
    let element = element(document, tag, class);
    element.set_text_content(Some(text));
    element
}
pub fn attribute(element: &Element, name: &str, value: &str) {
    let _ = element.set_attribute(name, value);
}
pub fn style(element: &HtmlElement, name: &str, value: &str) {
    if element.style().get_property_value(name).unwrap_or_default() != value {
        let _ = element.style().set_property(name, value);
    }
}
pub(super) fn pixels(value: f64) -> String {
    format!("{}px", (value * 1e4).round() / 1e4)
}
pub(super) fn set_class(element: &Element, class: &str, on: bool) {
    let _ = element.class_list().toggle_with_force(class, on);
}
pub(super) fn append(parent: &DomNode, child: &DomNode) {
    let _ = parent.append_child(child);
}
