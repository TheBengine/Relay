// SPDX-License-Identifier: AGPL-3.0-or-later

//! The class names of the editor that is being drawn, and the DOM elements it makes.

use std::cell::Cell;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextClasses {
    pub bold: &'static str,
    pub italic: &'static str,
    pub underline: &'static str,
    pub strikethrough: &'static str,
    pub code: &'static str,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Theme {
    pub paragraph: &'static str,
    /// Nothing here: texts get no class.
    pub text: Option<TextClasses>,
}

thread_local! {
    static CURRENT: Cell<Theme> = const {
        Cell::new(Theme { paragraph: "", text: None })
    };
}

pub fn current() -> Theme {
    CURRENT.get()
}

pub(super) fn with<R>(theme: Theme, f: impl FnOnce() -> R) -> R {
    let before = CURRENT.replace(theme);
    let result = f();
    CURRENT.set(before);
    result
}

pub fn element(tag: &'static str) -> HtmlElement {
    let made = view::dom::document().create_element(wasm_bindgen::intern(tag));
    made.unwrap_or_else(|_| view::dom::body().into()).unchecked_into()
}

pub fn add_classes(dom: &Element, classes: &str) {
    for class in classes.split_ascii_whitespace() {
        let _ = dom.class_list().add_1(class);
    }
}

pub fn remove_if_empty(dom: &Element, name: &str) {
    if dom.get_attribute(name).as_deref() == Some("") {
        let _ = dom.remove_attribute(name);
    }
}
