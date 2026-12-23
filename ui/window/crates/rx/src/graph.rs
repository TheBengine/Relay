// SPDX-License-Identifier: AGPL-3.0-or-later

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::rc::{Rc, Weak};

/// How far a node is behind the values it was made from.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Fresh {
    Clean,
    /// Something further up changed; ask the dependencies whether it matters.
    Check,
    Dirty,
}

pub(crate) enum Kind {
    Source,
    /// Recomputes the value and answers whether it became a different one.
    Computed(Box<dyn Fn() -> bool>),
    Reaction(Box<dyn Fn()>),
}

pub(crate) struct Node {
    id: u64,
    pub(crate) fresh: Cell<Fresh>,
    /// By id, so that what was made first (a parent component) is told first.
    subs: RefCell<BTreeMap<u64, Weak<Node>>>,
    deps: RefCell<Vec<Rc<Node>>>,
    /// The last tracked run that already noted this node.
    seen: Cell<u64>,
    kind: Kind,
}

struct Run {
    number: u64,
    deps: Vec<Rc<Node>>,
}

#[derive(Default)]
struct Graph {
    next: Cell<u64>,
    /// `None` on top means: reads are not remembered.
    runs: RefCell<Vec<Option<Run>>>,
    pending: RefCell<VecDeque<Rc<Node>>>,
    batches: Cell<u32>,
    flushing: Cell<bool>,
}

thread_local! {
    static GRAPH: Graph = Graph::default();
}

fn next_number() -> u64 {
    GRAPH.with(|graph| {
        let number = graph.next.get() + 1;
        graph.next.set(number);
        number
    })
}

impl Node {
    pub(crate) fn new(kind: Kind, fresh: Fresh) -> Rc<Self> {
        Rc::new(Self {
            id: next_number(),
            fresh: Cell::new(fresh),
            subs: RefCell::default(),
            deps: RefCell::default(),
            seen: Cell::new(0),
            kind,
        })
    }

    pub(crate) fn source() -> Rc<Self> {
        Self::new(Kind::Source, Fresh::Clean)
    }

    /// Notes that whatever runs now has read this node.
    pub(crate) fn track(self: &Rc<Self>) {
        GRAPH.with(|graph| {
            if let Some(Some(run)) = graph.runs.borrow_mut().last_mut() {
                if self.seen.replace(run.number) != run.number {
                    run.deps.push(self.clone());
                }
            }
        });
    }

    /// Runs `f` and makes this node depend on exactly what `f` read.
    ///
    /// Here and below, what does not depend on the type stands in functions of its own:
    /// code around a closure is made once for every closure, and there are thousands.
    pub(crate) fn run_tracked<R>(self: &Rc<Self>, f: impl FnOnce() -> R) -> R {
        begin_tracked();
        let result = f();
        self.end_tracked();
        result
    }

    #[inline(never)]
    fn end_tracked(self: &Rc<Self>) {
        let run = GRAPH
            .with(|graph| graph.runs.borrow_mut().pop())
            .flatten()
            .expect("tracked runs end in the order they began");
        // `seen` may have been overwritten by a nested run, so compare by id.
        let old = std::mem::take(&mut *self.deps.borrow_mut());
        for dep in &run.deps {
            dep.subs.borrow_mut().entry(self.id).or_insert_with(|| Rc::downgrade(self));
        }
        let mut now: Vec<u64> = run.deps.iter().map(|dep| dep.id).collect();
        now.sort_unstable();
        for dep in old {
            if now.binary_search(&dep.id).is_err() {
                dep.subs.borrow_mut().remove(&self.id);
            }
        }
        *self.deps.borrow_mut() = run.deps;
    }

    pub(crate) fn forget_dependencies(&self) {
        for dep in std::mem::take(&mut *self.deps.borrow_mut()) {
            dep.subs.borrow_mut().remove(&self.id);
        }
    }

    fn subscribers(&self) -> Vec<Rc<Node>> {
        self.subs.borrow().values().filter_map(Weak::upgrade).collect()
    }

    /// The value behind this node was replaced by a different one.
    pub(crate) fn changed(&self) {
        for sub in self.subscribers() {
            sub.mark(Fresh::Dirty);
        }
        flush();
    }

    fn mark(self: &Rc<Self>, to: Fresh) {
        let was = self.fresh.get();
        if to > was {
            self.fresh.set(to);
        }
        if was != Fresh::Clean {
            return;
        }
        match self.kind {
            Kind::Source => {}
            Kind::Computed(_) => {
                for sub in self.subscribers() {
                    sub.mark(Fresh::Check);
                }
            }
            Kind::Reaction(_) => {
                GRAPH.with(|graph| graph.pending.borrow_mut().push_back(self.clone()));
            }
        }
    }

    /// Brings a computed value up to date; for a reaction, settles whether it has to run.
    pub(crate) fn refresh(self: &Rc<Self>) {
        if self.fresh.get() == Fresh::Check {
            let deps = self.deps.borrow().clone();
            for dep in deps {
                dep.refresh();
                if self.fresh.get() == Fresh::Dirty {
                    break;
                }
            }
        }
        match &self.kind {
            Kind::Source => {}
            Kind::Computed(compute) => {
                if self.fresh.replace(Fresh::Clean) == Fresh::Dirty && compute() {
                    for sub in self.subscribers() {
                        // A clean one is running and has yet to read this value: marked now, it would stay
                        // marked without waiting for its turn, and never hear of a change again.
                        if sub.fresh.get() != Fresh::Clean {
                            sub.fresh.set(Fresh::Dirty);
                        }
                    }
                }
            }
            Kind::Reaction(_) => {
                if self.fresh.get() == Fresh::Check {
                    self.fresh.set(Fresh::Clean);
                }
            }
        }
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        self.forget_dependencies();
    }
}

/// Runs what waits, unless a batch is open or this is already running further out.
pub(crate) fn flush() {
    let start = GRAPH.with(|graph| graph.batches.get() == 0 && !graph.flushing.get());
    if !start {
        return;
    }
    GRAPH.with(|graph| graph.flushing.set(true));
    let mut rounds = 0u32;
    while let Some(node) = GRAPH.with(|graph| graph.pending.borrow_mut().pop_front()) {
        rounds += 1;
        assert!(rounds < 100_000, "reactions keep triggering each other");
        node.refresh();
        if node.fresh.replace(Fresh::Clean) == Fresh::Dirty {
            if let Kind::Reaction(run) = &node.kind {
                untracked(run);
            }
        }
    }
    GRAPH.with(|graph| graph.flushing.set(false));
}

/// Changes made inside `f` are seen together, after `f`: MobX's `runInAction`.
pub fn batch<R>(f: impl FnOnce() -> R) -> R {
    begin_batch();
    let result = f();
    end_batch();
    result
}

#[inline(never)]
fn begin_batch() {
    GRAPH.with(|graph| graph.batches.set(graph.batches.get() + 1));
}

#[inline(never)]
fn end_batch() {
    GRAPH.with(|graph| graph.batches.set(graph.batches.get() - 1));
    flush();
}

#[inline(never)]
fn begin_tracked() {
    let number = next_number();
    GRAPH.with(|graph| {
        graph.runs.borrow_mut().push(Some(Run { number, deps: Vec::new() }));
    });
}

#[inline(never)]
fn begin_untracked() {
    GRAPH.with(|graph| graph.runs.borrow_mut().push(None));
}

#[inline(never)]
fn end_untracked() {
    GRAPH.with(|graph| graph.runs.borrow_mut().pop());
}

/// Whether a [`batch`] is open.
pub fn is_batching() -> bool {
    GRAPH.with(|graph| graph.batches.get() > 0)
}

/// Reads inside `f` create no dependency.
pub fn untracked<R>(f: impl FnOnce() -> R) -> R {
    begin_untracked();
    let result = f();
    end_untracked();
    result
}

/// Something that runs again when what it read has changed, at a time of its
/// owner's choosing. This is what a component is to the state.
pub struct Observer(Rc<Node>);

impl Observer {
    /// `stale` is told each time something read by the last [`Observer::run`] changed.
    pub fn new(stale: impl Fn() + 'static) -> Self {
        Self(Node::new(Kind::Reaction(Box::new(stale)), Fresh::Clean))
    }

    pub fn run<R>(&self, f: impl FnOnce() -> R) -> R {
        // It reads the newest values now, so what changed before this is settled.
        self.0.fresh.set(Fresh::Clean);
        self.0.run_tracked(f)
    }

    /// Forgets everything it read; it is not told of changes any more.
    pub fn stop(&self) {
        self.0.forget_dependencies();
    }
}
