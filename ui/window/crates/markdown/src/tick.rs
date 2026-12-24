// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/Tick.ts

//! A clock that only runs while something on the page shows how long ago it was.

use rx::Obs;
use std::cell::{Cell, RefCell};
use view::prelude::*;

thread_local! {
    static SECOND: Obs<f64> = Obs::new(second());
    static WATCHERS: Cell<usize> = const { Cell::new(0) };
    static CLOCK: RefCell<Option<Timer>> = const { RefCell::new(None) };
}

fn second() -> f64 {
    (base::time::now() / 1000.0).floor()
}

fn tick() {
    if !dom::document().hidden() {
        SECOND.with(|now| now.set(second()));
    }
}

/// `Tick.nowSecond`: the time in seconds; who reads it is drawn again every second while [`keep_ticking`] is held.
pub fn now_second() -> f64 {
    SECOND.with(Obs::get)
}

pub fn keep_ticking() -> Cleanup {
    WATCHERS.with(|watchers| watchers.set(watchers.get() + 1));
    if WATCHERS.with(Cell::get) == 1 {
        tick();
        CLOCK.with(|clock| clock.replace(Some(Timer::every(1000, tick))));
    }
    Cleanup::new(|| {
        WATCHERS.with(|watchers| watchers.set(watchers.get() - 1));
        if WATCHERS.with(Cell::get) == 0 {
            CLOCK.with(RefCell::take);
        }
    })
}
