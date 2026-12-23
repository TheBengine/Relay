// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalMutations.ts

//! Watches for changes of the page that the field did not make itself: takes over typed text, undoes the rest.

use super::dom::{self, Points};
use super::editor::Editor;
use super::node::Key;
use super::selection::RangeSel;
use super::update::{self, UpdateOptions};
use super::wide::Wide;
use super::{input, reconciler};
use std::cell::Cell;
use wasm_bindgen::prelude::*;
use web_sys::{HtmlElement, MutationObserver, MutationObserverInit, MutationRecord, Node, NodeList};

const TEXT_ENTRY_MS: f64 = 100.0;

thread_local! {
    static PROCESSING: Cell<bool> = const { Cell::new(false) };
    static LAST_TEXT_ENTRY: Cell<f64> = const { Cell::new(0.0) };
}
pub(super) fn is_processing() -> bool {
    PROCESSING.get()
}

pub(super) struct Observer {
    inner: MutationObserver,
    _listener: Closure<dyn FnMut(js_sys::Array)>,
}
impl Observer {
    pub fn disconnect(&self) {
        self.inner.disconnect();
    }
    pub fn observe(&self, root: &HtmlElement) {
        let what = MutationObserverInit::new();
        what.set_character_data(true);
        what.set_child_list(true);
        what.set_subtree(true);
        let _ = self.inner.observe_with_options(root, &what);
    }
}

fn now() -> f64 {
    view::dom::window().performance().map_or(0.0, |performance| performance.now())
}

/// Makes the observer; it starts when the next state is shown.
pub(super) fn observe(editor: &Editor) {
    thread_local! {
        static LISTENING: Cell<bool> = const { Cell::new(false) };
    }
    if !LISTENING.replace(true) {
        let note = Closure::<dyn Fn()>::new(|| LAST_TEXT_ENTRY.set(now()));
        let window = view::dom::window();
        let _ = window.add_event_listener_with_callback_and_bool("textInput", note.as_ref().unchecked_ref(), true);
        note.forget();
    }
    let weak = editor.downgrade();
    let listener = Closure::<dyn FnMut(js_sys::Array)>::new(move |records: js_sys::Array| {
        if let Some(editor) = weak.upgrade() {
            flush(&editor, records, false);
        }
    });
    if let Ok(inner) = MutationObserver::new(listener.as_ref().unchecked_ref()) {
        *editor.0.observer.borrow_mut() = Some(Observer { inner, _listener: listener });
    }
}

fn take_records(editor: &Editor) -> Option<js_sys::Array> {
    Some(editor.0.observer.borrow().as_ref()?.inner.take_records())
}
/// Looks at what was noticed so far, now.
pub(super) fn flush_root(editor: &Editor, rerender_text: bool, if_recorded: bool) {
    if let Some(records) = take_records(editor).filter(|records| !if_recorded || records.length() > 0) {
        flush(editor, records, rerender_text);
    }
}

fn records_of(records: js_sys::Array) -> Vec<MutationRecord> {
    records.iter().map(|record| record.unchecked_into()).collect()
}
fn nodes_of(list: NodeList) -> impl Iterator<Item = Node> {
    (0..list.length()).filter_map(move |at| list.item(at))
}

/// The nearest element or text of the field around a DOM node, unless a chip lies between.
fn managed_pair(start: &Node, editor: &Editor) -> Option<(HtmlElement, Key)> {
    let state = editor.state();
    let mut at = Some(start.clone());
    while let Some(node) = at.filter(|node| !dom::is_unmanaged(node)) {
        if let Some(key) = dom::key_on(&node, editor.id()).filter(|key| state.has(*key)) {
            return dom::as_html(&node).filter(|_| !key.is_decorator()).map(|dom| (dom.clone(), key));
        }
        at = node.parent_element().map(Into::into);
    }
    None
}

fn takes_text(selection: Option<&RangeSel>, target: &Node, key: Key) -> bool {
    let other_format = selection.is_some_and(|it| it.anchor.key() == key && it.format() != key.format());
    !other_format && dom::as_text(target).is_some() && key.is_attached()
}

fn flush(editor: &Editor, records: js_sys::Array, rerender_text: bool) {
    let records = records_of(records);
    PROCESSING.set(true);
    let flush_text = editor.0.input.unprocessed.borrow().is_none() && now() - LAST_TEXT_ENTRY.get() > TEXT_ENTRY_MS;
    let is_typed = |record: &MutationRecord| record.type_() == "characterData";
    let pending = editor.pending().filter(|_| !editor.0.updating.get());
    let skip_transforms = pending.is_some_and(|pending| pending.0.skips_transforms.get())
        && !(flush_text && !rerender_text && records.iter().any(is_typed));
    let options = UpdateOptions { skip_transforms, ..UpdateOptions::default() };
    editor.update_sync_with(options, || apply(editor, &records, rerender_text, flush_text));
    PROCESSING.set(false);
}

fn apply(editor: &Editor, records: &[MutationRecord], rerender_text: bool, flush_text: bool) {
    let selection = update::selection().or_else(|| editor.state().selection().map(|selection| selection.copy()));
    let mut spoiled: Vec<(HtmlElement, Key)> = Vec::new();
    let mut put_back = false;
    for record in records {
        let Some(target) = record.target() else { continue };
        let Some((node_dom, key)) = managed_pair(&target, editor) else { continue };
        if record.type_() == "characterData" {
            if rerender_text {
                if key.is_text() && key.is_attached() {
                    key.mark_dirty();
                }
            } else if flush_text && key.is_text() && takes_text(selection.as_ref(), &target, key) {
                take_text(&target, key);
            }
            continue;
        }
        put_back = true;
        for added in nodes_of(record.added_nodes()) {
            let is_ours = match dom::key_on(&added, editor.id()) {
                Some(key) => editor.element_of(key).is_some_and(|dom| dom.is_same_node(Some(&added))),
                None => dom::is_unmanaged(&added),
            };
            if !is_ours && added.parent_node().as_ref() == Some(&target) {
                let _ = target.remove_child(&added);
            }
        }
        for removed in nodes_of(record.removed_nodes()) {
            let is_break = dom::as_html(&removed).is_some_and(|dom| dom.has_attribute("data-lexical-managed-linebreak"));
            if is_break {
                let is_in = |node: &Node| node.parent_node().as_ref() == Some(&target);
                let before = match (record.next_sibling(), record.previous_sibling()) {
                    (None, _) => None,
                    (Some(next), _) if is_in(&next) => Some(next),
                    (_, None) => target.first_child(),
                    (_, Some(prev)) if is_in(&prev) => prev.next_sibling(),
                    _ => None,
                };
                let _ = target.insert_before(&removed, before.as_ref());
            }
            match spoiled.iter_mut().find(|(dom, _)| *dom == node_dom) {
                Some(entry) => entry.1 = key,
                None => spoiled.push((node_dom.clone(), key)),
            }
        }
    }
    for (dom, key) in spoiled {
        if key.is_element() {
            restore_children(editor, &dom, key);
        } else {
            key.mark_dirty();
        }
    }
    for record in take_records(editor).map(records_of).unwrap_or_default() {
        for added in nodes_of(record.added_nodes()) {
            let Some(dom) = dom::as_html(&added) else { continue };
            let is_managed = dom.has_attribute("data-lexical-managed-linebreak");
            if dom.node_name() == "BR" && dom::key_on(dom, editor.id()).is_none() && !is_managed {
                dom.remove();
            }
        }
    }
    take_records(editor);
    if put_back && selection.is_some() {
        update::set_selection(selection);
    }
}

fn take_text(target: &Node, key: Key) {
    let points = dom::selection().map(|selection| Points::of(&selection));
    let points = points.filter(|points| points.anchor.as_ref() == Some(target));
    if let Some(text) = dom::as_text(target) {
        let offsets = points.map(|points| (points.anchor_offset, points.focus_offset));
        input::update_text(key, Wide::from_js(&dom::text_data(text)), offsets, false);
    }
}

/// `ElementNode.reconcileObservedMutation`: the children as they were shown last, in their places.
fn restore_children(editor: &Editor, parent: &HtmlElement, key: Key) {
    if dom::managed_break(parent).is_some() {
        reconciler::put_managed_break(parent);
    }
    let line_break: Option<Node> = dom::managed_break(parent).map(Into::into);
    let mut at = parent.first_child().filter(|first| Some(first) != line_break.as_ref());
    for child in editor.read_latest(|| key.children()) {
        let Some(right) = editor.element_of(child).map(Node::from) else { continue };
        let mut next = at.clone();
        let mut next_key = None;
        while let Some(node) = &next {
            next_key = dom::key_on(node, editor.id());
            if next_key.is_some() || !dom::is_unmanaged(node) {
                break;
            }
            next = node.next_sibling();
        }
        if next.as_ref() != Some(&right) {
            let before = if next_key.is_some() { next } else { at.or_else(|| line_break.clone()) };
            let _ = parent.insert_before(&right, before.as_ref());
        }
        at = right.next_sibling();
    }
}
