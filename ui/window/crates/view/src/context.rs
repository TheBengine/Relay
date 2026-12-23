// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::node::{IntoNode, Node, ProviderNode};
use std::any::Any;
use std::rc::Rc;

/// `createContext(default)`:
/// a plain `static`, for example
/// `pub static SIZE: Context<u32> = Context::new(|| 16);`
pub struct Context<T: 'static> {
    pub(crate) default: fn() -> T,
}

pub(crate) struct ContextValue {
    pub context: usize,
    pub value: Rc<dyn Any>,
    pub same: fn(&dyn Any, &dyn Any) -> bool,
}

impl<T: Clone + PartialEq + 'static> Context<T> {
    pub const fn new(default: fn() -> T) -> Self {
        Self { default }
    }

    pub(crate) fn id(&'static self) -> usize {
        std::ptr::from_ref(self) as usize
    }

    /// `<Context.Provider value={value}>children</Context.Provider>`; in `jsx!`: `{SIZE.provide(20, jsx!{...})}`.
    /// Readers render again when the value becomes a different one.
    pub fn provide(&'static self, value: T, children: impl IntoNode) -> Node {
        fn same<T: PartialEq + 'static>(a: &dyn Any, b: &dyn Any) -> bool {
            a.downcast_ref::<T>() == b.downcast_ref::<T>()
        }
        Node::Provider(Rc::new(ProviderNode {
            key: None,
            value: ContextValue { context: self.id(), value: Rc::new(value), same: same::<T> },
            children: children.into_node(),
        }))
    }

    pub(crate) fn read(&'static self, found: Option<Rc<dyn Any>>) -> T {
        match found {
            Some(value) => value.downcast_ref::<T>().expect("a context keeps its type").clone(),
            None => (self.default)(),
        }
    }
}

