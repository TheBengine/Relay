// SPDX-License-Identifier: AGPL-3.0-or-later

//! The few things that are one call in JavaScript and many from here.

use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, HtmlElement};

#[wasm_bindgen(inline_js = r#"
export function tag(node, id) { node.__rw = id; }
export function owner(node) {
	for (; node; node = node.parentNode) { const id = node.__rw; if (id !== undefined) return id; }
	return 0;
}
export function listen(on, kind, f, capture, passive) { on.addEventListener(kind, f, {capture, passive}); }
export function value(node) { return node.value ?? ''; }
export function checked(node) { return !!node.checked; }
const TEXT = new Set(['color','date','datetime','datetime-local','email','month','number','password','range','search','tel','text','time','url','week']);
export function is_text_input(node) { return node.nodeName === 'TEXTAREA' || (node.nodeName === 'INPUT' && TEXT.has(node.type)); }
export function is_tick(node) { return node.nodeName === 'INPUT' && (node.type === 'checkbox' || node.type === 'radio'); }
export function is_form_control(node) { const n = node.nodeName; return n === 'INPUT' || n === 'TEXTAREA' || n === 'SELECT'; }
export function set_value(node, value) { if (node.nodeName === 'INPUT' && node.type === 'number' ? node.value != value : node.value !== value) node.value = value; }
export function set_default_value(node, value) { node.defaultValue = value; }
export function set_checked(node, value) { if (node.checked !== value) node.checked = value; }
export function set_property(node, name, value) { node[name] = value; }
export function selection_of(node) {
	const n = node.nodeName; if (n !== 'INPUT' && n !== 'TEXTAREA') return undefined;
	try { return [node.selectionStart, node.selectionEnd, node.selectionDirection]; } catch { return undefined; }
}
export function refocus(node, selection) {
	if (!node.isConnected || document.activeElement === node) return;
	const kept = []; for (let n = node.parentElement; n; n = n.parentElement) if (n.scrollTop || n.scrollLeft) kept.push([n, n.scrollLeft, n.scrollTop]);
	node.focus({preventScroll: true});
	if (selection && selection[0] !== null) try { node.setSelectionRange(...selection); } catch {}
	for (const [n, x, y] of kept) { n.scrollLeft = x; n.scrollTop = y; }
}
let channel, waiting;
export function soon(f) {
	if (!channel) { channel = new MessageChannel(); channel.port1.onmessage = () => { const g = waiting; waiting = undefined; g?.(); }; }
	waiting = f; channel.port2.postMessage(0);
}
"#)]
extern "C" {
    pub fn tag(node: &web_sys::Node, id: u32);
    pub fn owner(node: &JsValue) -> u32;
    pub fn listen(on: &web_sys::EventTarget, kind: &str, f: &js_sys::Function, capture: bool, passive: bool);
    pub fn value(node: &JsValue) -> String;
    pub fn checked(node: &JsValue) -> bool;
    pub fn is_text_input(node: &JsValue) -> bool;
    pub fn is_tick(node: &JsValue) -> bool;
    pub fn is_form_control(node: &JsValue) -> bool;
    pub fn set_value(node: &Element, value: &str);
    pub fn set_default_value(node: &Element, value: &str);
    pub fn set_checked(node: &Element, value: bool);
    pub fn set_property(node: &Element, name: &str, value: &JsValue);
    pub fn selection_of(node: &Element) -> JsValue;
    pub fn refocus(node: &Element, selection: &JsValue);
    /// Runs after the browser had a chance to draw; the last one asked for wins.
    pub fn soon(f: &js_sys::Function);
}

thread_local! {
    static DOCUMENT: Document = web_sys::window().and_then(|window| window.document()).expect("a page");
}

pub fn window() -> web_sys::Window {
    web_sys::window().expect("a page")
}

pub fn document() -> Document {
    DOCUMENT.with(Document::clone)
}

pub fn body() -> HtmlElement {
    DOCUMENT.with(|document| document.body().expect("a body"))
}

pub(crate) fn create(tag: &'static str, svg: bool) -> Element {
    DOCUMENT.with(|document| {
        let tag = wasm_bindgen::intern(tag);
        if svg {
            document.create_element_ns(Some(wasm_bindgen::intern("http://www.w3.org/2000/svg")), tag)
        } else {
            document.create_element(tag)
        }
        .unwrap_or_else(|_| panic!("<{tag}> is no element"))
    })
}

/// Writes a panic to the console before the program stops.
pub fn show_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::panic::set_hook(Box::new(|info| web_sys::console::error_1(&info.to_string().into())));
    });
}
