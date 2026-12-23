// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/moderation/state/ReportFlows.ts

//! The questions of a report, fetched once for each kind and language.

use base::Str;
use host::log::Logger;
use rx::{untracked, ObsMap};
use state::app::report_flow_commands::{fetch_report_flow, ReportFlowResponse};
use state::runtime_config;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

const LOGGER: Logger = Logger::new("ReportFlows");
const SURFACE: &str = "in_app";

#[derive(Clone)]
pub enum LoadState {
    Loading,
    Loaded { flow: Rc<ReportFlowResponse>, product_name: Str },
    Error,
}

impl PartialEq for LoadState {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Loading, Self::Loading) | (Self::Error, Self::Error) => true,
            (Self::Loaded { flow, product_name }, Self::Loaded { flow: other, product_name: name }) => {
                Rc::ptr_eq(flow, other) && product_name == name
            }
            _ => false,
        }
    }
}

type Key = (&'static str, Str);

struct Flows {
    entries: ObsMap<Key, LoadState>,
    /// The number of the request that still counts, for each key.
    pending: RefCell<HashMap<Key, u32>>,
    last_request: Cell<u32>,
}

thread_local! {
    static FLOWS: &'static Flows = Box::leak(Box::new(Flows {
        entries: ObsMap::new(),
        pending: RefCell::default(),
        last_request: Cell::new(0),
    }));
}

fn flows() -> &'static Flows {
    FLOWS.with(|flows| *flows)
}

pub fn register() {
    state::app::resettable_states::register("ReportFlows", || {
        flows().pending.borrow_mut().clear();
        flows().entries.clear();
    });
}

fn product_name() -> Str {
    untracked(|| runtime_config().product_name())
}

/// Followed while drawing.
pub fn state_of(target: &'static str, locale: &Str) -> Option<LoadState> {
    flows().entries.get(&(target, locale.clone()))
}

fn fetch(key: Key, when_it_fails: LoadState) {
    let number = flows().last_request.get() + 1;
    flows().last_request.set(number);
    flows().pending.borrow_mut().insert(key.clone(), number);
    view::spawn(async move {
        let answer = fetch_report_flow(key.0, SURFACE, &key.1).await;
        if flows().pending.borrow().get(&key) != Some(&number) {
            return;
        }
        flows().pending.borrow_mut().remove(&key);
        let state = match answer {
            Ok(flow) => LoadState::Loaded { flow: Rc::new(flow), product_name: product_name() },
            Err(error) => {
                LOGGER.error(format!("Failed to load report flow: {error}"));
                when_it_fails
            }
        };
        flows().entries.insert(key, state);
    });
}

pub fn load(target: &'static str, locale: Str) {
    let key = (target, locale);
    let is_loaded = matches!(untracked(|| flows().entries.get(&key)), Some(LoadState::Loaded { .. }));
    if is_loaded || flows().pending.borrow().contains_key(&key) {
        return;
    }
    flows().entries.insert(key.clone(), LoadState::Loading);
    fetch(key, LoadState::Error);
}

/// The questions name the product, so they are asked for again when its name has changed.
fn sync_product_name(key: Key) {
    view::spawn(async move {
        if let Err(error) = runtime_config().revalidate_discovery().await {
            LOGGER.warn(format!("Failed to refresh discovery for a report flow: {error}"));
            return;
        }
        let Some(current) = untracked(|| flows().entries.get(&key)) else { return };
        let is_renamed = matches!(&current, LoadState::Loaded { product_name: name, .. } if *name != product_name());
        if is_renamed && !flows().pending.borrow().contains_key(&key) {
            fetch(key, current);
        }
    });
}

pub fn revalidate(target: &'static str, locale: Str) {
    load(target, locale.clone());
    sync_product_name((target, locale));
}

pub fn restart(target: &'static str, locale: Str) {
    let key = (target, locale);
    flows().pending.borrow_mut().remove(&key);
    flows().entries.remove(&key);
    revalidate(key.0, key.1);
}
