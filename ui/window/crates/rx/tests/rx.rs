// SPDX-License-Identifier: AGPL-3.0-or-later

use rx::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn count(f: impl Fn() + 'static) -> (Rc<Cell<u32>>, Disposer) {
    let runs = Rc::new(Cell::new(0));
    let seen = runs.clone();
    (runs, autorun(move || { seen.set(seen.get() + 1); f(); }))
}

#[test]
fn autorun_follows_what_it_read_last() {
    let (which, a, b) = (Rc::new(Obs::new(true)), Rc::new(Obs::new(1)), Rc::new(Obs::new(2)));
    let seen = Rc::new(RefCell::new(vec![]));
    let d = { let (which, a, b, seen) = (which.clone(), a.clone(), b.clone(), seen.clone());
        autorun(move || seen.borrow_mut().push(if which.get() { a.get() } else { b.get() })) };
    b.set(20); a.set(10); which.set(false); a.set(11); b.set(21);
    assert_eq!(*seen.borrow(), [1, 10, 20, 21]);
    d.dispose(); b.set(22);
    assert_eq!(seen.borrow().len(), 4);
}

#[test]
fn an_equal_value_runs_nothing_and_a_batch_runs_once() {
    let a = Rc::new(Obs::new(1)); let b = Rc::new(Obs::new(1));
    let (runs, _d) = { let (a, b) = (a.clone(), b.clone()); count(move || { a.get(); b.get(); }) };
    a.set(1); assert_eq!(runs.get(), 1);
    batch(|| { a.set(2); b.set(2); assert_eq!(runs.get(), 1); });
    assert_eq!(runs.get(), 2);
}

#[test]
fn a_computed_value_stops_changes_that_do_not_matter() {
    let n = Rc::new(Obs::new(1)); let made = Rc::new(Cell::new(0));
    let even = { let (n, made) = (n.clone(), made.clone()); Rc::new(Computed::new(move || { made.set(made.get() + 1); n.get() % 2 == 0 })) };
    let twice = { let even = even.clone(); Rc::new(Computed::new(move || even.get() as i32 * 2)) };
    let (runs, _d) = { let twice = twice.clone(); count(move || { twice.get(); }) };
    n.set(3); assert_eq!((runs.get(), made.get()), (1, 2));
    n.set(4); assert_eq!((runs.get(), made.get(), twice.get()), (2, 3, 2));
    twice.get(); assert_eq!(made.get(), 3);
}

#[test]
fn a_diamond_runs_once_with_both_sides_new() {
    let n = Rc::new(Obs::new(1)); let seen = Rc::new(RefCell::new(vec![]));
    let l = { let n = n.clone(); Computed::new(move || n.get() + 1) }; let r = { let n = n.clone(); Computed::new(move || n.get() * 10) };
    let _d = { let seen = seen.clone(); autorun(move || seen.borrow_mut().push((l.get(), r.get()))) };
    n.set(2); assert_eq!(*seen.borrow(), [(2, 10), (3, 20)]);
}

#[test]
fn map_readers_depend_on_their_key() {
    let m = Rc::new(ObsMap::<String, i32>::new());
    let (one, _a) = { let m = m.clone(); count(move || { m.get("a"); }) };
    let (keys, _b) = { let m = m.clone(); count(move || { m.keys(); }) };
    let (all, _c) = { let m = m.clone(); count(move || { m.values(); }) };
    m.insert("b".into(), 1); assert_eq!((one.get(), keys.get(), all.get()), (1, 2, 2));
    m.insert("a".into(), 1); assert_eq!((one.get(), keys.get(), all.get()), (2, 3, 3));
    m.insert("a".into(), 1); m.insert("a".into(), 2); assert_eq!((one.get(), keys.get(), all.get()), (3, 3, 4));
    m.replace([("b".to_string(), 1), ("a".to_string(), 2)]); assert_eq!((one.get(), keys.get(), all.get()), (3, 3, 4));
    m.replace([("a".to_string(), 2)]); assert_eq!((one.get(), keys.get(), all.get()), (3, 4, 5));
    m.remove("a"); assert_eq!((one.get(), keys.get(), all.get()), (4, 5, 6)); assert_eq!(m.len(), 0);
}

#[test]
fn reactions_may_write_and_when_runs_once() {
    let a = Rc::new(Obs::new(0)); let b = Rc::new(Obs::new(0)); let hits = Rc::new(Cell::new(0));
    let _d = { let b = b.clone(); let a = a.clone(); reaction(move || a.get(), move |new, _| b.set(new * 2)) };
    let _w = { let b = b.clone(); let hits = hits.clone(); when(move || b.get() > 2, move || hits.set(hits.get() + 1)) };
    a.set(1); assert_eq!((b.get(), hits.get()), (2, 0)); a.set(2); a.set(3); assert_eq!((b.get(), hits.get()), (6, 1));
}

#[test]
fn a_stopped_observer_is_silent() {
    let a = Rc::new(Obs::new(0)); let told = Rc::new(Cell::new(0));
    let o = { let told = told.clone(); Observer::new(move || told.set(told.get() + 1)) };
    o.run(|| a.get()); a.set(1); a.set(2); assert_eq!(told.get(), 2); o.stop(); a.set(3); assert_eq!(told.get(), 2);
}

store!(fn total() -> Obs<i32> = Obs::new(5););

#[test]
fn a_store_is_one_and_the_same() {
    total().set(6);
    assert_eq!(total().get(), 6);
}

#[test]
fn a_reader_of_two_computed_values_that_change_together_goes_on_hearing() {
    let source = Rc::new(Obs::new(1));
    let doubled = |add: i32| {
        let source = source.clone();
        Rc::new(Computed::new(move || source.get() * 2 + add))
    };
    let (first, second) = (doubled(0), doubled(1));
    let sum = {
        let (first, second) = (first.clone(), second.clone());
        Rc::new(Computed::new(move || first.get() + second.get()))
    };
    let heard = Rc::new(RefCell::new(Vec::new()));
    let (told, both) = (heard.clone(), sum.clone());
    let _reaction = autorun(move || told.borrow_mut().push((first.get(), second.get(), both.get())));
    (2..5).for_each(|n| source.set(n));
    assert_eq!(*heard.borrow(), [(2, 3, 5), (4, 5, 9), (6, 7, 13), (8, 9, 17)]);
}

/// Told of a value that was read before one worked out from it: both are behind when the observer runs again.
#[test]
fn an_observer_stays_told_after_a_computed_changed_while_it_ran() {
    let told = Rc::new(Cell::new(0));
    let observer = { let told = told.clone(); Observer::new(move || told.set(told.get() + 1)) };
    let (open, active) = (Obs::new(true), Rc::new(Obs::new(1)));
    let is_active = { let active = active.clone(); Computed::new(move || active.get() == 1) };
    let read = || observer.run(|| (open.get(), is_active.get()));
    assert_eq!(read(), (true, true));
    batch(|| {
        open.set(false);
        active.set(2);
    });
    assert_eq!((told.get(), read()), (1, (false, false)));
    active.set(1);
    assert_eq!((told.get(), read()), (2, (false, true)));
}
