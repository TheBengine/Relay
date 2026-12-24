// SPDX-License-Identifier: AGPL-3.0-or-later

//! `Copy` handles to values that belong to a component, so that closures can
//! use state and refs without cloning anything first.

use std::any::Any;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::marker::PhantomData;
use std::rc::Rc;

/// A place is given to a new value only after this many others were freed.
/// Timers and promises often look at a ref shortly after their component is
/// gone; they still find the last value.
const REST: usize = 8192;

struct Slot {
    age: u32,
    value: Option<Rc<dyn Any>>,
    #[cfg(debug_assertions)]
    owners: Option<Vec<String>>,
}

#[derive(Default)]
struct Arena {
    slots: Vec<Slot>,
    free: VecDeque<u32>,
}

thread_local! {
    static ARENA: RefCell<Arena> = RefCell::default();
}

pub(crate) struct Handle<T> {
    index: u32,
    age: u32,
    of: PhantomData<fn() -> T>,
}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Handle<T> {}
impl<T> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl<T: 'static> Handle<T> {
    pub fn new(value: T) -> Self {
        let (index, age) = keep(Rc::new(value));
        Self { index, age, of: PhantomData }
    }

    pub fn value(self) -> Rc<T> {
        match find(self.index, self.age) {
            Some(value) => value.downcast().expect("a handle keeps its type"),
            None => gone(std::any::type_name::<T>(), self.index),
        }
    }
    /// `None` when the component was gone for so long that its place went to somebody else.
    pub fn if_there(self) -> Option<Rc<T>> {
        find(self.index, self.age)?.downcast().ok()
    }
}

// Not generic, so that they are made once and not for every type.

#[inline(never)]
fn keep(value: Rc<dyn Any>) -> (u32, u32) {
    let (index, age, old) = ARENA.with(|arena| {
        let arena = &mut *arena.borrow_mut();
        if arena.free.len() > REST {
            let index = arena.free.pop_front().expect("just counted");
            let slot = &mut arena.slots[index as usize];
            slot.age += 1;
            (index, slot.age, slot.value.replace(value))
        } else {
            arena.slots.push(Slot {
                age: 0,
                value: Some(value),
                #[cfg(debug_assertions)]
                owners: None,
            });
            (arena.slots.len() as u32 - 1, 0, None)
        }
    });
    drop(old);
    (index, age)
}

#[inline(never)]
fn find(index: u32, age: u32) -> Option<Rc<dyn Any>> {
    ARENA.with(|arena| {
        let arena = arena.borrow();
        let slot = &arena.slots[index as usize];
        (slot.age == age).then(|| slot.value.clone()).flatten()
    })
}

#[cold]
#[inline(never)]
#[cfg_attr(not(debug_assertions), allow(unused_variables))]
fn gone(what: &str, index: u32) -> ! {
    #[cfg(debug_assertions)]
    if let Some(owners) = ARENA.with(|arena| arena.borrow().slots[index as usize].owners.clone()) {
        panic!("a {what} was read long after its component was gone; the place had {owners:?}, the newest last");
    }
    panic!("a {what} was read long after its component was gone")
}

/// Says in a debug build where the hook stands that a place belongs to; the last few are kept.
#[cfg(debug_assertions)]
pub(crate) fn note_owner(id: u64, at: &'static std::panic::Location<'static>) {
    ARENA.with(|arena| {
        let owners = &mut arena.borrow_mut().slots[id as u32 as usize].owners;
        let owners = owners.get_or_insert_default();
        if owners.len() == 4 {
            owners.remove(0);
        }
        owners.push(format!("{}:{} (age {})", at.file(), at.line(), id >> 32));
    });
}

impl<T> Handle<T> {
    /// The handle that had this [`Handle::id`]; it must have been one of a `T`.
    pub fn from_id(id: u64) -> Self {
        Self { index: id as u32, age: (id >> 32) as u32, of: PhantomData }
    }
    pub fn id(&self) -> u64 {
        u64::from(self.age) << 32 | u64::from(self.index)
    }
}

/// The owner is gone; the place rests before someone else gets it.
pub(crate) fn release(id: u64) {
    ARENA.with(|arena| arena.borrow_mut().free.push_back(id as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::{Ref, State};

    /// Makes new ones until one gets the place of `old`, which is gone.
    fn successor<T>(old: u64, make: impl Fn() -> T, id: impl Fn(&T) -> u64) -> T {
        release(old);
        loop {
            let new = make();
            if id(&new) as u32 == old as u32 {
                return new;
            }
            release(id(&new));
        }
    }

    #[test]
    fn a_late_answer_for_a_component_long_gone_does_nothing() {
        let state = State::new(1);
        let new_state = successor(state.id(), || State::new(5), State::id);
        state.set(2);
        state.set_always(2);
        state.update(|value| *value = 2);
        assert_eq!(new_state.get(), 5);

        let place = Ref::new(1);
        let new_place = successor(place.id(), || Ref::new(5), Ref::id);
        place.set(2);
        assert_eq!(new_place.get(), 5);
    }
}
