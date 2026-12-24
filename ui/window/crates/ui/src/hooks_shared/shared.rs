// SPDX-License-Identifier: AGPL-3.0-or-later

use std::any::Any;
use std::ops::Deref;
use std::rc::Rc;

/// A list that compares as an array does in JavaScript: equal only to itself.
/// For props, state and dependencies whose rows are costly or impossible to compare.
pub struct Shared<T>(Rc<Vec<T>>);

impl<T> Shared<T> {
    pub fn new(list: Vec<T>) -> Self {
        Self(Rc::new(list))
    }
}
impl<T: 'static> Shared<T> {
    /// Stands for this very list, whatever is in it.
    pub fn identity(&self) -> Rc<dyn Any> {
        self.0.clone()
    }
}
impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<T> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl<T> Default for Shared<T> {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}
impl<T> Deref for Shared<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.0
    }
}
impl<T> From<Vec<T>> for Shared<T> {
    fn from(list: Vec<T>) -> Self {
        Self::new(list)
    }
}
impl<T> FromIterator<T> for Shared<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        Self::new(items.into_iter().collect())
    }
}
