// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/nodes/LexicalTextNode.ts (createDOM and updateDOM)

use super::node::{classes_of, format, NodeData};
use super::theme::{self, add_classes, element, remove_if_empty};
use super::update;
use super::wide::Wide;
use view::dom::document;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, Node};

/// Stands after the text while an input method writes in it.
pub const COMPOSITION_SUFFIX: &str = "\u{200B}";

fn outer_tag(format: u32) -> Option<&'static str> {
    [
        (format::CODE, "code"),
        (format::HIGHLIGHT, "mark"),
        (format::SUBSCRIPT, "sub"),
        (format::SUPERSCRIPT, "sup"),
    ]
    .into_iter()
    .find(|(flag, _)| format & flag != 0)
    .map(|(_, tag)| tag)
}

fn inner_tag(format: u32) -> &'static str {
    if format & format::BOLD != 0 {
        "strong"
    } else if format & format::ITALIC != 0 {
        "em"
    } else {
        "span"
    }
}

fn set_classes(prev: u32, next: u32, dom: &Element) {
    if let Some(classes) = theme::current().text {
        let (gone, now) = (classes_of(prev, &classes), classes_of(next, &classes));
        for class in now.iter().filter(|class| !gone.contains(class)) {
            add_classes(dom, class);
        }
        for class in gone.iter().filter(|class| !now.contains(class)) {
            for class in class.split_ascii_whitespace() {
                let _ = dom.class_list().remove_1(class);
            }
        }
        remove_if_empty(dom, "class");
    }
}

/// What to take out and put in to get from one text to the other: (at, removed, inserted).
fn difference(from: &Wide, to: &Wide) -> (i32, i32, Wide) {
    let (a, b) = (from.units(), to.units());
    let left = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    let right = a[left..].iter().rev().zip(b[left..].iter().rev()).take_while(|(a, b)| a == b).count();
    (left as i32, (a.len() - left - right) as i32, Wide::from_units(&b[left..b.len() - right]))
}

fn set_text(node: &NodeData, dom: &Element) {
    let Some(body) = node.text() else { return };
    let composing = update::composition_key() == Some(node.key);
    let text = if composing { body.text.concat(&COMPOSITION_SUFFIX.into()) } else { body.text.clone() };
    match dom.first_child().and_then(|child| child.dyn_into::<web_sys::Text>().ok()) {
        Some(child) => {
            let now = Wide::from_js(&child.data_js());
            if now != text {
                let (at, remove, insert) = difference(&now, &text);
                child.replace_js(at, remove, &insert.js());
            }
        }
        None => {
            let _ = dom.insert_before(&text_node(&text), dom.first_child().as_ref());
        }
    }
}

fn text_node(text: &Wide) -> Node {
    super::dom::create_text(&document(), &text.js()).into()
}

pub fn create(node: &NodeData) -> HtmlElement {
    let Some(body) = node.text() else { return element("span") };
    let inner = element(inner_tag(body.format));
    let dom = match outer_tag(body.format) {
        Some(tag) => {
            let outer = element(tag);
            let _ = outer.append_child(&inner);
            outer
        }
        None => inner.clone(),
    };
    if body.format & format::CODE != 0 {
        let _ = dom.set_attribute("spellcheck", "false");
    }
    set_text(node, &inner);
    set_classes(0, body.format, &inner);
    if !body.style.is_empty() {
        dom.style().set_css_text(&body.style);
    }
    dom
}

pub fn update(node: &NodeData, prev: &NodeData, dom: &HtmlElement) -> bool {
    let (Some(next), Some(before)) = (node.text(), prev.text()) else { return true };
    let (outer, prev_outer) = (outer_tag(next.format), outer_tag(before.format));
    let (inner, prev_inner) = (inner_tag(next.format), inner_tag(before.format));
    if outer.unwrap_or(inner) != prev_outer.unwrap_or(prev_inner) {
        return true;
    }
    if outer == prev_outer && inner != prev_inner {
        let Some(old) = dom.first_child() else { return true };
        let new = element(inner);
        set_text(node, &new);
        set_classes(0, next.format, &new);
        let _ = dom.replace_child(&new, &old);
        return false;
    }
    let holder: Element = match (outer, prev_outer) {
        (Some(_), Some(_)) => match dom.first_element_child() {
            Some(child) => child,
            None => return true,
        },
        _ => dom.clone().into(),
    };
    set_text(node, &holder);
    if before.format != next.format {
        set_classes(before.format, next.format, &holder);
    }
    if before.style != next.style {
        dom.style().set_css_text(&next.style);
        remove_if_empty(dom, "style");
    }
    false
}

trait TextJs {
    fn data_js(&self) -> js_sys::JsString;
    fn replace_js(&self, at: i32, remove: i32, insert: &js_sys::JsString);
}
impl TextJs for web_sys::Text {
    fn data_js(&self) -> js_sys::JsString {
        super::dom::text_data(self)
    }
    fn replace_js(&self, at: i32, remove: i32, insert: &js_sys::JsString) {
        super::dom::replace_data(self, at, remove, insert);
    }
}
