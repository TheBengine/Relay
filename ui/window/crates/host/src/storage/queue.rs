// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/state/PersistentStorageWriteQueue.ts

//! Writes go to the database in the background, in batches, the newest value of each key only.

use super::backend::{self, Backend, Told, Write};
use super::Failure;
use crate::turns::{spawn, Waiting};
use indexmap::IndexMap;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

const BATCH: usize = 256;

type Place = (String, String);

struct Pending {
    /// `None` removes.
    value: Option<String>,
    if_absent: bool,
    generation: u64,
}

pub(super) struct Queue {
    pub backend: Backend,
    pending: RefCell<IndexMap<Place, Pending>>,
    in_flight: RefCell<HashSet<Place>>,
    failed: RefCell<HashSet<Place>>,
    generations: RefCell<HashMap<Place, u64>>,
    running: Cell<bool>,
    idle: Waiting,
}

fn place(scope: &str, key: &str) -> Place {
    (scope.into(), key.into())
}

impl Queue {
    pub fn new() -> Self {
        Self {
            backend: Backend::new(),
            pending: RefCell::default(),
            in_flight: RefCell::default(),
            failed: RefCell::default(),
            generations: RefCell::default(),
            running: Cell::new(false),
            idle: Waiting::new(),
        }
    }

    pub fn put(&'static self, scope: &str, key: &str, value: Option<String>) {
        self.add(scope, key, value, false);
    }

    pub fn put_if_absent(&'static self, scope: &str, key: &str, value: String) {
        self.add(scope, key, Some(value), true);
    }

    fn add(&'static self, scope: &str, key: &str, value: Option<String>, if_absent: bool) {
        let place = place(scope, key);
        self.failed.borrow_mut().remove(&place);
        let generation = self.advance(&place);
        let mut pending = self.pending.borrow_mut();
        pending.shift_remove(&place);
        pending.insert(place, Pending { value, if_absent, generation });
        drop(pending);
        if !self.running.replace(true) {
            spawn(self.run());
        }
    }

    fn advance(&self, place: &Place) -> u64 {
        let mut generations = self.generations.borrow_mut();
        let generation = generations.entry(place.clone()).or_default();
        *generation += 1;
        *generation
    }

    pub fn generation(&self, scope: &str, key: &str) -> u64 {
        self.generations.borrow().get(&place(scope, key)).copied().unwrap_or(0)
    }

    pub fn is_outstanding(&self, scope: &str, key: &str) -> bool {
        let place = place(scope, key);
        self.pending.borrow().contains_key(&place) || self.in_flight.borrow().contains(&place)
    }

    pub fn has_failed(&self, scope: &str, key: &str) -> bool {
        self.failed.borrow().contains(&place(scope, key))
    }

    /// What is on its way for a scope (or for all) no longer counts.
    pub fn invalidate(&self, scope: Option<&str>) {
        let within = |place: &Place| scope.is_none_or(|scope| place.0 == scope);
        self.pending.borrow_mut().retain(|place, _| !within(place));
        self.failed.borrow_mut().retain(|place| !within(place));
        self.generations.borrow_mut().iter_mut().filter(|(place, _)| within(place)).for_each(|(_, generation)| *generation += 1);
    }

    /// Goes on when everything is written.
    pub async fn flush(&self) {
        self.idle.until(|| !self.running.get()).await;
    }

    async fn run(&self) {
        loop {
            let batch: Vec<(Place, Pending)> = {
                let mut pending = self.pending.borrow_mut();
                let size = pending.len().min(BATCH);
                pending.drain(..size).collect()
            };
            if batch.is_empty() {
                break;
            }
            self.in_flight.borrow_mut().extend(batch.iter().map(|(place, _)| place.clone()));
            let (mut writes, mut written, mut removed) = (Vec::new(), Vec::new(), Vec::new());
            for (place, Pending { value, if_absent, generation }) in batch {
                match value {
                    Some(value) => {
                        writes.push(Write { scope: place.0.clone(), key: place.1.clone(), value, if_absent });
                        written.push((place, generation));
                    }
                    None => removed.push((place, generation)),
                }
            }
            if !writes.is_empty() {
                let result = self.backend.write(&writes).await;
                written.into_iter().for_each(|(place, generation)| self.settle(place, generation, &result));
            }
            for (place, generation) in removed {
                let result = self.backend.remove(&place.0, &place.1).await;
                self.settle(place, generation, &result);
            }
        }
        self.running.set(false);
        self.idle.look_again();
    }

    fn settle(&self, place: Place, generation: u64, result: &Result<(), Failure>) {
        self.in_flight.borrow_mut().remove(&place);
        if self.generation(&place.0, &place.1) != generation {
            return;
        }
        match result {
            Ok(()) => backend::publish(&Told::Commit(place.0, place.1), generation),
            Err(error) => {
                super::complain(&format!("\"{}\" was not written in scope \"{}\": {error}", place.1, place.0));
                self.failed.borrow_mut().insert(place);
            }
        }
    }
}
