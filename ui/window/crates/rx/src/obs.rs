// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::graph::Node;
use std::cell::RefCell;
use std::rc::Rc;

/// One observable value.
pub struct Obs<T> {
    value: RefCell<T>,
    node: Rc<Node>,
}

impl<T: 'static> Obs<T> {
    pub fn new(value: T) -> Self {
        Self { value: RefCell::new(value), node: Node::source() }
    }

    pub fn get(&self) -> T
    where
        T: Clone,
    {
        self.with(T::clone)
    }

    /// Looks at the value without cloning it. `f` must not write to this same value.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.node.track();
        f(&self.value.borrow())
    }

    pub fn get_untracked(&self) -> T
    where
        T: Clone,
    {
        self.value.borrow().clone()
    }

    /// Writes the value; nothing happens when it is equal to the present one.
    pub fn set(&self, value: T)
    where
        T: PartialEq,
    {
        if *self.value.borrow() != value {
            self.set_always(value);
        }
    }

    /// Writes the value and tells everyone, equal or not.
    pub fn set_always(&self, value: T) {
        let old = self.value.replace(value);
        drop(old);
        self.node.changed();
    }

    /// Changes the value in place and tells everyone.
    pub fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let result = f(&mut self.value.borrow_mut());
        self.node.changed();
        result
    }
}

impl<T: Default + 'static> Default for Obs<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}
