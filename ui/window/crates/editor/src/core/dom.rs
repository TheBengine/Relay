// SPDX-License-Identifier: AGPL-3.0-or-later

//! Marks on DOM nodes, and calls that take text as it is (UTF-16 with halves).

use super::node::Key;
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, Event, EventTarget, HtmlElement, Node, Range, Selection, Text};

#[wasm_bindgen(inline_js = r#"
export function set_key(dom, editor, key) { dom.__lexicalKey = key; dom.__lexicalKeyOf = editor; }
export function key_on(dom, editor) { return dom && dom.__lexicalKeyOf === editor ? dom.__lexicalKey : undefined; }
export function key_near(dom, editor) {
	for (; dom; dom = dom.parentElement ?? null) if (dom.__lexicalKeyOf === editor) return dom.__lexicalKey;
	return undefined;
}
export function clear_key(dom) { dom.__lexicalKey = dom.__lexicalKeyOf = undefined; }
export function set_editor(dom, editor) { if (editor) dom.__lexicalEditor = editor; else delete dom.__lexicalEditor; }
export function editor_on(dom) { return (dom && dom.__lexicalEditor) || 0; }
export function editor_near(dom) { for (; dom; dom = dom.parentElement) if (dom.__lexicalEditor) return dom.__lexicalEditor; return 0; }
export function set_unmanaged(dom) { dom.__lexicalUnmanaged = dom.__lexicalCapturedSelection = true; }
export function is_unmanaged(dom) { return dom.__lexicalUnmanaged === true; }
export function captures_selection(dom, editor) {
	for (; dom; dom = dom.parentElement) { if (dom.__lexicalCapturedSelection === true) return true; if (dom.__lexicalKeyOf === editor) return false; }
	return false;
}
export function managed_break(dom) { return dom.__lexicalLineBreak || undefined; }
export function set_managed_break(dom, br) { dom.__lexicalLineBreak = br; }
export function has_pair_or_emoji(text) { return /[\uD800-\uDBFF][\uDC00-\uDFFF]/.test(text) || /\p{Emoji}/u.test(text); }
export function create_text(document, text) { return document.createTextNode(text); }
export function text_data(text) { return text.data; }
export function replace_data(text, at, remove, insert) { text.replaceData(at, remove, insert); }
export function add_scroll_top(dom, by) { dom.scrollTop += by; }
export function caret_from_point(x, y) { const at = document.caretPositionFromPoint?.(x, y, { shadowRoots: [] }); return at ? [at.offsetNode, at.offset] : []; }
export function position_from_point_js(x, y) { const p = document.caretPositionFromPoint?.(x, y); if (p) return [p.offsetNode, p.offset]; const r = document.caretPositionFromPoint ? null : document.caretRangeFromPoint(x, y); return r ? [r.startContainer, r.startOffset] : []; }
export function clipboard(event) { return event.clipboardData ?? undefined; }
export function is_rtl(dom) { return getComputedStyle(dom).direction === 'rtl'; }
export function random_uuid() { return crypto.randomUUID(); }
export function range_from_point(x, y) { return document.caretRangeFromPoint(x, y) ?? undefined; }
export function current_event() { return window.event ?? undefined; }
export function base_and_extent(selection, a, ao, f, fo) { try { selection.setBaseAndExtent(a, ao, f, fo); } catch {} }
export function modify(selection, alter, direction, granularity) { selection.modify(alter, direction, granularity); }
export function selection_kind(selection) { return selection.type; }
export function target_ranges(event) { return event.getTargetRanges ? event.getTargetRanges() : []; }
export function units(text) { const n = text.length, out = new Uint16Array(n); for (let i = 0; i < n; i++) out[i] = text.charCodeAt(i); return out; }
export function from_units(units) { let s = ''; for (let i = 0; i < units.length; i += 8192) s += String.fromCharCode.apply(null, units.subarray(i, i + 8192)); return s; }
export function event_data(event) { return event.data ?? undefined; }
export function transfer(event) { return event.dataTransfer ?? event.clipboardData ?? undefined; }
export function get_data(transfer, kind) { return transfer.getData(kind); }
export function set_data(transfer, kind, text) { transfer.setData(kind, text); }
export function has_kind(transfer, kind) { return transfer.types.includes(kind); }
"#)]
extern "C" {
    pub fn set_key(dom: &Node, editor: u32, key: u32);
    #[wasm_bindgen(js_name = key_on)]
    fn key_on_js(dom: &Node, editor: u32) -> Option<u32>;
    #[wasm_bindgen(js_name = key_near)]
    fn key_near_js(dom: &Node, editor: u32) -> Option<u32>;
    pub fn clear_key(dom: &Node);
    /// 0 takes the mark away.
    pub fn set_editor(dom: &Node, editor: u32);
    pub fn editor_on(dom: &Node) -> u32;
    /// The editor a DOM node lies in; 0 is none.
    pub fn editor_near(dom: &Node) -> u32;
    pub fn set_unmanaged(dom: &Node);
    pub fn is_unmanaged(dom: &Node) -> bool;
    pub fn captures_selection(dom: &Node, editor: u32) -> bool;
    /// The `<br>` that keeps a last empty line open.
    pub fn managed_break(dom: &Node) -> Option<HtmlElement>;
    pub fn set_managed_break(dom: &Node, line_break: Option<&HtmlElement>);
    pub fn has_pair_or_emoji(text: &js_sys::JsString) -> bool;
    pub fn create_text(document: &Document, text: &js_sys::JsString) -> Text;
    pub fn text_data(text: &Text) -> js_sys::JsString;
    pub fn replace_data(text: &Text, at: i32, remove: i32, insert: &js_sys::JsString);
    pub fn add_scroll_top(dom: &Element, by: f64);
    /// The node and offset under the mouse; empty when there is none.
    pub fn caret_from_point(x: f64, y: f64) -> js_sys::Array;
    fn position_from_point_js(x: f64, y: f64) -> js_sys::Array;
    pub fn clipboard(event: &Event) -> Option<web_sys::DataTransfer>;
    pub fn is_rtl(dom: &Element) -> bool;
    pub fn random_uuid() -> String;
    pub fn range_from_point(x: f64, y: f64) -> Option<Range>;
    /// The event the browser is handing out right now.
    pub fn current_event() -> Option<Event>;
    pub fn base_and_extent(selection: &Selection, a: &Node, a_offset: i32, f: &Node, f_offset: i32);
    pub fn modify(selection: &Selection, alter: &str, direction: &str, granularity: &str);
    pub fn selection_kind(selection: &Selection) -> String;
    pub fn target_ranges(event: &Event) -> js_sys::Array;
    pub fn units(text: &js_sys::JsString) -> Vec<u16>;
    pub fn from_units(units: &[u16]) -> js_sys::JsString;
    pub fn event_data(event: &Event) -> Option<js_sys::JsString>;
    pub fn transfer(event: &Event) -> Option<web_sys::DataTransfer>;
    pub fn get_data(transfer: &web_sys::DataTransfer, kind: &str) -> js_sys::JsString;
    pub fn set_data(transfer: &web_sys::DataTransfer, kind: &str, text: &js_sys::JsString);
    pub fn has_kind(transfer: &web_sys::DataTransfer, kind: &str) -> bool;
}

pub fn key_on(dom: &Node, editor: u32) -> Option<Key> {
    key_on_js(dom, editor).map(Key)
}
pub fn key_near(dom: &Node, editor: u32) -> Option<Key> {
    key_near_js(dom, editor).map(Key)
}

/// `caretPositionFromPoint`; next to a decorator it says more than the range does.
pub fn position_from_point(x: f64, y: f64) -> Option<(Node, u32)> {
    let found = position_from_point_js(x, y);
    Some((found.get(0).dyn_into().ok()?, found.get(1).as_f64()? as u32))
}

pub fn as_html(node: &Node) -> Option<&HtmlElement> {
    (node.node_type() == Node::ELEMENT_NODE).then(|| node.unchecked_ref())
}
pub fn as_text(node: &Node) -> Option<&Text> {
    (node.node_type() == Node::TEXT_NODE).then(|| node.unchecked_ref())
}
/// The first text inside, following first children.
pub fn first_text(node: &Node) -> Option<Text> {
    let mut node = Some(node.clone());
    while let Some(at) = node {
        if let Some(text) = as_text(&at) {
            return Some(text.clone());
        }
        node = at.first_child();
    }
    None
}
pub fn target_node(target: Option<EventTarget>) -> Option<Node> {
    target?.dyn_into().ok()
}
pub fn selection() -> Option<Selection> {
    view::dom::window().get_selection().ok().flatten()
}
pub fn active_element() -> Option<Element> {
    view::dom::document().active_element()
}

/// Both ends of the browser's selection, or of a range.
#[derive(Clone)]
pub struct Points {
    pub anchor: Option<Node>,
    pub anchor_offset: i32,
    pub focus: Option<Node>,
    pub focus_offset: i32,
}
impl Points {
    pub fn of(selection: &Selection) -> Self {
        Self {
            anchor: selection.anchor_node(),
            anchor_offset: selection.anchor_offset() as i32,
            focus: selection.focus_node(),
            focus_offset: selection.focus_offset() as i32,
        }
    }
    pub fn of_range(range: &Range) -> Self {
        Self {
            anchor: range.start_container().ok(),
            anchor_offset: range.start_offset().unwrap_or(0) as i32,
            focus: range.end_container().ok(),
            focus_offset: range.end_offset().unwrap_or(0) as i32,
        }
    }
}
