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
// As React does it: the default, which is the attribute or the text inside, follows the value.
export function set_value(node, value) {
	const number = node.nodeName === 'INPUT' && node.type === 'number';
	// A new textarea starts with the cursor before its text, an input with it behind.
	if (node.nodeName === 'TEXTAREA' && !node.__rt) node.defaultValue = value;
	if (number ? node.value != value : node.value !== value) node.value = value;
	if (node.nodeName === 'SELECT') return;
	const known = number && node.value == value ? node.value : value;
	if (node.defaultValue !== known || (!known && node.nodeName === 'INPUT' && !node.hasAttribute('value'))) node.defaultValue = known;
}
export function set_default_value(node, value) { node.defaultValue = value; }
export function set_checked(node, value) { if (node.checked !== value) node.checked = value; }
// As React's value tracker: knows what the field held when a program last set it.
export function track(node) {
	if (node.__rt) return;
	const field = is_tick(node) ? 'checked' : 'value', own = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(node), field);
	let known = String(node[field]);
	Object.defineProperty(node, field, {configurable: true, enumerable: own.enumerable, get() { return own.get.call(this); }, set(v) { own.set.call(this, v); known = String(own.get.call(this)); }});
	node.__rt = () => { const was = known; known = String(own.get.call(node)); return was !== known; };
}
export function has_changed(node) { return node.__rt ? node.__rt() : true; }
export function set_property(node, name, value) { node[name] = value; }
export function selection_of(node) {
	const n = node.nodeName; if (n !== 'INPUT' && n !== 'TEXTAREA') return undefined;
	try { return [node.selectionStart, node.selectionEnd, node.selectionDirection]; } catch { return undefined; }
}
export function scroll_top(node) { return node.scrollTop; }
export function set_scroll_top(node, value) { node.scrollTop = value; }
export function scroll_left(node) { return node.scrollLeft; }
export function set_scroll_left(node, value) { node.scrollLeft = value; }
export function client_x(event) { return event.clientX; }
export function client_y(event) { return event.clientY; }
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
    pub fn track(node: &Element);
    /// Whether the user changed the field since it was last asked or set.
    pub fn has_changed(node: &JsValue) -> bool;
    pub fn set_property(node: &Element, name: &str, value: &JsValue);
    pub fn selection_of(node: &Element) -> JsValue;
    // With their fractions; `web_sys` cuts these to whole numbers.
    pub fn scroll_top(node: &Element) -> f64;
    pub fn set_scroll_top(node: &Element, value: f64);
    pub fn scroll_left(node: &Element) -> f64;
    pub fn set_scroll_left(node: &Element, value: f64);
    pub fn client_x(event: &web_sys::MouseEvent) -> f64;
    pub fn client_y(event: &web_sys::MouseEvent) -> f64;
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

/// The address of a file that comes with the window (scripts/page.py): its folder changes with every version.
pub fn own_file(name: &str) -> String {
    let folder = document().query_selector("meta[name=relay-own-files]").ok().flatten().and_then(|meta| meta.get_attribute("content"));
    format!("{}{name}", folder.as_deref().unwrap_or("/assets/"))
}

thread_local! {
    static LOCAL_STORAGE: Option<web_sys::Storage> = window().local_storage().ok().flatten();
    static SESSION_STORAGE: Option<web_sys::Storage> = window().session_storage().ok().flatten();
}
/// `getProtectedLocalStorage`; use this and not the browser's own name for it, see [`protect_storage`].
pub fn local_storage() -> Option<web_sys::Storage> {
    LOCAL_STORAGE.with(Clone::clone)
}
/// `getProtectedSessionStorage`
pub fn session_storage() -> Option<web_sys::Storage> {
    SESSION_STORAGE.with(Clone::clone)
}
/// `installBrowserStorageAccessProtection`: from here on nothing that gets into the page finds the storages by their names.
/// Our own scripts take them when they are loaded, which is before this.
pub fn protect_storage() {
    LOCAL_STORAGE.with(|_| ());
    SESSION_STORAGE.with(|_| ());
    for name in ["localStorage", "sessionStorage", "indexedDB", "caches"] {
        let _ = js_sys::Reflect::delete_property(&window(), &name.into());
    }
}

/// Writes a panic to the console before the program stops.
pub fn show_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::panic::set_hook(Box::new(|info| web_sys::console::error_1(&info.to_string().into())));
    });
}
