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
            None => gone(std::any::type_name::<T>()),
        }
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
            arena.slots.push(Slot { age: 0, value: Some(value) });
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
fn gone(what: &str) -> ! {
    panic!("a {what} was used long after its component was gone")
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
