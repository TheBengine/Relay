// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::graph::{Fresh, Kind, Node};
use std::cell::RefCell;
use std::rc::{Rc, Weak};

/// A value made from other observable values. It is worked out when someone
/// asks, kept until something it read changes, and only tells its readers
/// when the new value differs.
pub struct Computed<T> {
    value: Rc<RefCell<Option<T>>>,
    node: Rc<Node>,
}

impl<T: PartialEq + 'static> Computed<T> {
    pub fn new(compute: impl Fn() -> T + 'static) -> Self {
        let value: Rc<RefCell<Option<T>>> = Rc::default();
        let kept = value.clone();
        let node = Rc::new_cyclic(|this: &Weak<Node>| {
            let this = this.clone();
            Node::computed(move || {
                let Some(node) = this.upgrade() else { return false };
                let new = node.run_tracked(&compute);
                let different = kept.borrow().as_ref() != Some(&new);
                if different {
                    let old = kept.borrow_mut().replace(new);
                    drop(old);
                }
                different
            })
        });
        Self { value, node }
    }

    pub fn get(&self) -> T
    where
        T: Clone,
    {
        self.with(T::clone)
    }

    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.node.track();
        self.node.refresh();
        f(self.value.borrow().as_ref().expect("a refreshed value is there"))
    }
}

impl Node {
    fn computed(compute: impl Fn() -> bool + 'static) -> Self {
        Rc::into_inner(Node::new(Kind::Computed(Box::new(compute)), Fresh::Dirty))
            .expect("a new node has one owner")
    }
}
