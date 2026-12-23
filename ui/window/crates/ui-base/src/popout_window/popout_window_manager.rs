// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/state/PopoutWindowManager.ts
//
// What is general in it. Calls and tiles, and whether windows are offered at
// all, belong to whoever keeps one; staying on top is Electron's.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use view::prelude::*;
use view::web::Window;

/// One window that is open or about to be. `T` says what is shown in it.
#[derive(Clone, PartialEq, Debug)]
pub struct PopoutDescriptor<T> {
    pub key: Str,
    /// Which opening of `key` this is: what is told late about an older one is not listened to.
    pub generation: u32,
    pub value: T,
}

/// Which windows are open: `rx::store!(pub fn call_windows() -> PopoutWindowManager<Shown> = PopoutWindowManager::new(8););`
/// One `PopoutWindow` is drawn for each of `open_popouts()`, with `existingWindow={manager.child_window(&key)}`,
/// `onWindowOpened` calling `attach_window` and `onClosed` calling `handle_window_closed`.
pub struct PopoutWindowManager<T: 'static> {
    popouts: Obs<Vec<PopoutDescriptor<T>>>,
    child_windows: RefCell<HashMap<Str, Window>>,
    next_generation: Cell<u32>,
    max: usize,
}

impl<T: Clone + PartialEq + 'static> PopoutWindowManager<T> {
    pub fn new(max: usize) -> Self {
        Self {
            popouts: Obs::new(Vec::new()),
            child_windows: RefCell::default(),
            next_generation: Cell::new(1),
            max,
        }
    }

    /// In the order in which they were opened.
    pub fn open_popouts(&self) -> Vec<PopoutDescriptor<T>> {
        self.popouts.get()
    }
    pub fn get(&self, key: &str) -> Option<PopoutDescriptor<T>> {
        self.popouts.with(|all| all.iter().find(|popout| &*popout.key == key).cloned())
    }
    pub fn is_open(&self, key: &str) -> bool {
        self.popouts.with(|all| all.iter().any(|popout| &*popout.key == key))
    }
    pub fn child_window(&self, key: &str) -> Option<Window> {
        self.child_windows.borrow().get(key).filter(|window| !window.closed().unwrap_or(true)).cloned()
    }

    /// To be called during a click, else the browser refuses. One that is open already comes to the front.
    pub fn open(&self, key: impl Into<Str>, width: u32, height: u32, value: T) -> bool {
        let key = key.into();
        if rx::untracked(|| self.is_open(&key)) {
            self.focus(&key);
            return true;
        }
        let refused = |why: &str| {
            web::console::warn_1(&format!("Ignored popout request for {key}: {why}").into());
            false
        };
        if rx::untracked(|| self.popouts.with(Vec::len)) >= self.max {
            return refused("popout capacity reached");
        }
        let features = format!("popup=yes,width={width},height={height}");
        let window = dom::window().open_with_url_and_target_and_features("", &key, &features).ok().flatten();
        let Some(window) = window else { return refused("the browser did not open it") };
        self.child_windows.borrow_mut().insert(key.clone(), window);
        let generation = self.next_generation.replace(self.next_generation.get() + 1);
        self.popouts.update(|all| all.push(PopoutDescriptor { key, generation, value }));
        true
    }

    pub fn focus(&self, key: &str) {
        if let Some(window) = self.child_window(key).filter(|_| rx::untracked(|| self.is_open(key))) {
            let _ = window.focus();
        }
    }

    fn is_current(&self, key: &str, generation: u32) -> bool {
        rx::untracked(|| self.get(key)).is_some_and(|popout| popout.generation == generation)
    }

    pub fn attach_window(&self, key: &str, generation: u32, window: Option<Window>) {
        if !self.is_current(key, generation) {
            return;
        }
        let mut windows = self.child_windows.borrow_mut();
        match window {
            Some(window) => drop(windows.insert(key.to_owned().into(), window)),
            None => drop(windows.remove(key)),
        }
    }

    pub fn handle_window_closed(&self, key: &str, generation: u32) {
        if self.is_current(key, generation) {
            self.child_windows.borrow_mut().remove(key);
            self.remove(key);
        }
    }

    pub fn close(&self, key: &str) {
        let window = self.child_windows.borrow_mut().remove(key);
        self.remove(key);
        if let Some(window) = window.filter(|window| !window.closed().unwrap_or(true)) {
            let _ = window.close();
        }
    }
    pub fn close_all(&self) {
        self.close_where(|_| true);
    }
    /// `closeConnectionBoundPopouts` and the like.
    pub fn close_where(&self, which: impl Fn(&T) -> bool) {
        for popout in rx::untracked(|| self.open_popouts()) {
            if which(&popout.value) {
                self.close(&popout.key);
            }
        }
    }

    fn remove(&self, key: &str) {
        if rx::untracked(|| self.is_open(key)) {
            self.popouts.update(|all| all.retain(|popout| &*popout.key != key));
        }
    }
}
