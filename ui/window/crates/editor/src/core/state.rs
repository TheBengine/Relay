// SPDX-License-Identifier: AGPL-3.0-or-later
// From @lexical/lexical 0.54.0 src/LexicalEditorState.ts

use super::node::{Body, ElementBody, Key, NodeData, Root, ROOT};
use super::selection::RangeSel;
use indexmap::IndexMap;
use rustc_hash::FxBuildHasher;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub type NodeMap = IndexMap<Key, Rc<NodeData>, FxBuildHasher>;

/// One version of everything in the field: the nodes and the selection.
#[derive(Clone)]
pub struct State(pub(super) Rc<StateInner>);

pub(super) struct StateInner {
    pub nodes: RefCell<NodeMap>,
    pub selection: RefCell<Option<RangeSel>>,
    pub flush_sync: Cell<bool>,
    pub read_only: Cell<bool>,
    pub skips_transforms: Cell<bool>,
}

impl PartialEq for State {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl State {
    fn new(nodes: NodeMap, selection: Option<RangeSel>) -> Self {
        Self(Rc::new(StateInner {
            nodes: RefCell::new(nodes),
            selection: RefCell::new(selection),
            flush_sync: Cell::new(false),
            read_only: Cell::new(false),
            skips_transforms: Cell::new(false),
        }))
    }
    pub fn empty() -> Self {
        let body = Body::Element(ElementBody::default());
        let root = NodeData { key: ROOT, parent: None, prev: None, next: None, class: Rc::new(Root), body };
        Self::new([(ROOT, Rc::new(root))].into_iter().collect(), None)
    }
    /// The same nodes to go on from, without the selection.
    pub(super) fn branch(&self) -> Self {
        Self::new(self.0.nodes.borrow().clone(), None)
    }
    pub(super) fn branch_with_selection(&self) -> Self {
        Self::new(self.0.nodes.borrow().clone(), self.selection().map(|selection| selection.copy()))
    }
    pub fn is_empty(&self) -> bool {
        self.0.nodes.borrow().len() <= 1 && self.0.selection.borrow().is_none()
    }
    pub fn node(&self, key: Key) -> Option<Rc<NodeData>> {
        self.0.nodes.borrow().get(&key).cloned()
    }
    pub fn has(&self, key: Key) -> bool {
        self.0.nodes.borrow().contains_key(&key)
    }
    pub fn selection(&self) -> Option<RangeSel> {
        self.0.selection.borrow().clone()
    }
    pub(super) fn set_selection(&self, selection: Option<RangeSel>) {
        *self.0.selection.borrow_mut() = selection;
    }
    /// The nodes of a kind, oldest first.
    pub(super) fn of_kind(&self, kind: &str) -> Vec<Key> {
        let nodes = self.0.nodes.borrow();
        let mut keys: Vec<Key> = nodes.values().filter(|node| node.class.kind() == kind).map(|node| node.key).collect();
        keys.sort_unstable();
        keys
    }
}
