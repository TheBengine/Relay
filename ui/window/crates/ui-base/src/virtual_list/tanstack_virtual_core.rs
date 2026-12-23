// SPDX-License-Identifier: AGPL-3.0-or-later
// From @tanstack/virtual-core 3.19: `Virtualizer`, as far as the window uses it.
//
// One column that scrolls vertically, rows known by their number, no scrolling
// to a row, no anchoring at the end, no iOS or WebKit. What is there follows
// the source: rows are first guessed, then measured, and a row that turns out
// taller or lower above the view moves the scroll position along.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};
use view::prelude::*;
use view::web::{Element, ResizeObserverEntry, ResizeObserverSize};

const IS_SCROLLING_RESET_DELAY: i32 = 150;

/// A row to make, with its place in the box that scrolls.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VirtualItem {
    pub index: usize,
    pub start: f64,
    pub end: f64,
    pub size: f64,
}

#[derive(Clone)]
pub struct VirtualizerOptions {
    pub count: usize,
    pub get_scroll_element: Callback<(), Option<HtmlElement>>,
    pub estimate_size: Callback<usize, f64>,
    /// Rows to make beyond the visible ones, on both sides.
    pub overscan: usize,
    /// How far down the list begins in the box that scrolls.
    pub scroll_margin: f64,
}

type Range = Option<(usize, usize)>;

#[derive(Clone, Copy)]
struct Clamped {
    target: f64,
    max_at_write: f64,
}

/// The list's own memory. [`super::use_virtualizer`] keeps one for a component.
pub(super) struct Core {
    pub options: RefCell<VirtualizerOptions>,
    pub on_change: Box<dyn Fn()>,
    me: Weak<Core>,
    scroll_element: RefCell<Option<HtmlElement>>,
    watching: RefCell<Option<(ResizeWatch, Listener)>>,
    reset: RefCell<Option<Timer>>,
    rows_watch: RefCell<Option<ResizeWatch>>,
    elements: RefCell<BTreeMap<usize, Element>>,
    /// What rows measured, by their number; stays when the list gets shorter.
    sizes: RefCell<BTreeMap<usize, f64>>,
    layout: RefCell<Vec<VirtualItem>>,
    /// The layout is right for the rows before this one, for this margin.
    built: Cell<usize>,
    built_margin: Cell<f64>,
    range: Cell<Range>,
    notified: Cell<(bool, Range)>,
    height: Cell<f64>,
    offset: Cell<f64>,
    is_scrolling: Cell<bool>,
    backward: Cell<bool>,
    pending_write: Cell<Option<f64>>,
    clamped: Cell<Option<Clamped>>,
    /// Content after the list in the same box.
    trailing: Cell<f64>,
    drawn_list_end: Cell<f64>,
    in_batch: Cell<bool>,
    batch_changed: Cell<bool>,
    /// Rows made while sizes are being told; watched from the next frame on.
    delivering: Cell<bool>,
    waiting: RefCell<Vec<Element>>,
    waiting_frame: RefCell<Option<Frame>>,
}

impl Core {
    pub fn new(options: VirtualizerOptions, on_change: impl Fn() + 'static) -> Rc<Self> {
        Rc::new_cyclic(|me| Self {
            options: RefCell::new(options),
            on_change: Box::new(on_change),
            me: me.clone(),
            scroll_element: RefCell::default(),
            watching: RefCell::default(),
            reset: RefCell::default(),
            rows_watch: RefCell::default(),
            elements: RefCell::default(),
            sizes: RefCell::default(),
            layout: RefCell::default(),
            built: Cell::new(0),
            built_margin: Cell::new(0.0),
            range: Cell::new(None),
            notified: Cell::new((false, None)),
            height: Cell::new(0.0),
            offset: Cell::new(0.0),
            is_scrolling: Cell::new(false),
            backward: Cell::new(false),
            pending_write: Cell::new(None),
            clamped: Cell::new(None),
            trailing: Cell::new(0.0),
            drawn_list_end: Cell::new(f64::INFINITY),
            in_batch: Cell::new(false),
            batch_changed: Cell::new(false),
            delivering: Cell::new(false),
            waiting: RefCell::default(),
            waiting_frame: RefCell::default(),
        })
    }

    fn handler<A: 'static>(&self, run: impl Fn(&Core, A) + 'static) -> impl Fn(A) + 'static {
        let me = self.me.clone();
        move |argument| {
            if let Some(core) = me.upgrade() {
                run(&core, argument);
            }
        }
    }

    // ---- where the rows are ----

    fn measure_layout(&self) {
        let (count, margin, estimate) = {
            let options = self.options.borrow();
            (options.count, options.scroll_margin, options.estimate_size.clone())
        };
        let changed = self.built_margin.replace(margin) != margin || self.layout.borrow().len() != count;
        let from = if changed { 0 } else { self.built.get() };
        if from >= count {
            self.layout.borrow_mut().truncate(count);
            self.built.set(count);
            return;
        }
        let mut start = match from.checked_sub(1).and_then(|before| self.layout.borrow().get(before).copied()) {
            Some(before) => before.end,
            None => margin,
        };
        let mut rows = Vec::with_capacity(count - from);
        for index in from..count {
            let measured = self.sizes.borrow().get(&index).copied();
            let size = measured.unwrap_or_else(|| estimate.call(index));
            rows.push(VirtualItem { index, start, end: start + size, size });
            start += size;
        }
        let mut layout = self.layout.borrow_mut();
        layout.truncate(from);
        layout.extend(rows);
        drop(layout);
        self.built.set(count);
    }

    fn list_end(&self) -> f64 {
        self.measure_layout();
        let margin = self.options.borrow().scroll_margin;
        self.layout.borrow().last().map_or(margin, |last| last.end).max(margin)
    }

    pub fn total_size(&self) -> f64 {
        let end = self.list_end();
        self.drawn_list_end.set(end);
        end - self.options.borrow().scroll_margin
    }

    fn calculate_range(&self) -> Range {
        let list_end = self.list_end();
        let layout = self.layout.borrow();
        let height = self.height.get();
        let range = layout.len().checked_sub(1).filter(|_| height != 0.0).map(|last| {
            if last == 0 {
                return (0, 0);
            }
            let offset = self.offset.get().min((list_end + self.trailing.get() - height).max(0.0));
            let start = layout.partition_point(|row| row.start <= offset).saturating_sub(1);
            let end = (start..last).find(|&index| layout[index].end >= offset + height).unwrap_or(last);
            (start, end)
        });
        self.range.set(range);
        range
    }

    pub fn items(&self) -> Vec<VirtualItem> {
        let range = self.calculate_range();
        self.notified.set((self.is_scrolling.get(), range));
        let Some((start, end)) = range else { return Vec::new() };
        let overscan = self.options.borrow().overscan;
        let layout = self.layout.borrow();
        let last = (end + overscan + 1).min(layout.len());
        layout.get(start.saturating_sub(overscan)..last).unwrap_or_default().to_vec()
    }

    fn maybe_notify(&self) {
        let now = (self.is_scrolling.get(), self.calculate_range());
        if self.notified.replace(now) != now {
            (self.on_change)();
        }
    }

    // ---- the box that scrolls ----

    fn element_max(&self) -> Option<f64> {
        let element = self.scroll_element.borrow();
        element.as_ref().map(|element| f64::from(element.scroll_height() - element.client_height()))
    }

    fn read_trailing(&self) {
        if let Some(max) = self.element_max() {
            self.trailing.set((max + self.height.get() - self.drawn_list_end.get()).max(0.0));
        }
    }

    fn write_offset(&self, target: f64) {
        self.pending_write.set(Some(target));
        let element = self.scroll_element.borrow().clone();
        if let Some(element) = element {
            let options = web::ScrollToOptions::new();
            options.set_top(target);
            element.scroll_to_with_scroll_to_options(&options);
        }
    }

    fn scrolled(&self, is_scrolling: bool) {
        let Some(element) = self.scroll_element.borrow().clone() else { return };
        let mut offset = dom::scroll_top(&element);
        if is_scrolling {
            self.read_trailing();
            if self.pending_write.get().is_none() && offset == self.offset.get() {
                return;
            }
        }
        // The browser may round what was written.
        if let Some(target) = self.pending_write.take().filter(|target| (offset - target).abs() < 1.5) {
            offset = target;
        }
        if self.clamped.get().is_some_and(|clamped| (offset - clamped.max_at_write).abs() >= 1.5) {
            self.clamped.set(None);
        }
        let before = self.offset.replace(offset);
        if !is_scrolling {
            self.backward.set(false);
        } else if before != offset {
            self.backward.set(offset < before);
        }
        self.is_scrolling.set(is_scrolling);
        self.maybe_notify();
    }

    pub fn cleanup(&self) {
        let watching = self.watching.take();
        let rows = (self.rows_watch.take(), self.waiting_frame.take(), self.waiting.take(), self.reset.take());
        drop((watching, rows));
        self.is_scrolling.set(false);
        self.backward.set(false);
        self.trailing.set(0.0);
        self.clamped.set(None);
        self.pending_write.set(None);
        self.scroll_element.replace(None);
    }

    /// After every render: finds the box that scrolls and follows it.
    pub fn will_update(&self) {
        let find = self.options.borrow().get_scroll_element.clone();
        let element = find.run();
        if *self.scroll_element.borrow() != element {
            self.cleanup();
            let Some(element) = element else { return self.maybe_notify() };
            self.scroll_element.replace(Some(element.clone()));
            let rows: Vec<Element> = self.elements.borrow().values().cloned().collect();
            rows.iter().for_each(|row| self.observe(row));

            let resized = self.handler(|core, _: Vec<ResizeObserverEntry>| core.read_height());
            self.read_height();
            let scroll = self.handler(|core, _: web::Event| {
                let ended = core.handler(|core, ()| core.scrolled(false));
                let old = core.reset.replace(Some(Timer::after(IS_SCROLLING_RESET_DELAY, move || ended(()))));
                drop(old);
                core.scrolled(true);
            });
            let listener = Listener::with(&element, "scroll", Listen::PASSIVE, scroll);
            self.watching.replace(Some((ResizeWatch::new(&[&element], resized), listener)));
            self.write_offset(self.offset.get());
            self.read_trailing();
            self.maybe_notify();
        }
        self.retry_clamped();
    }

    fn read_height(&self) {
        let height = self.scroll_element.borrow().as_ref().map(|element| f64::from(element.client_height()));
        if let Some(height) = height {
            self.height.set(height);
            self.maybe_notify();
        }
    }

    /// A correction the browser cut short because the list had not grown yet.
    fn retry_clamped(&self) {
        let (Some(Clamped { target, max_at_write }), Some(max)) = (self.clamped.get(), self.element_max()) else {
            return;
        };
        if max > max_at_write + 0.5 {
            self.clamped.set((target > max + 0.5).then_some(Clamped { target, max_at_write: max }));
            self.write_offset(target);
        }
    }

    // ---- the rows ----

    fn observe(&self, row: &Element) {
        if self.delivering.get() {
            self.waiting.borrow_mut().push(row.clone());
            if self.waiting_frame.borrow().is_none() {
                let watch = self.handler(|core, _: f64| {
                    let done = core.waiting_frame.take();
                    for row in core.waiting.take().iter().filter(|row| row.is_connected()) {
                        core.observe(row);
                    }
                    drop(done);
                });
                self.waiting_frame.replace(Some(Frame::next(watch)));
            }
            return;
        }
        if self.scroll_element.borrow().is_none() {
            return;
        }
        let missing = self.rows_watch.borrow().is_none();
        if missing {
            let sized = self.handler(|core, entries: Vec<ResizeObserverEntry>| core.rows_resized(&entries));
            self.rows_watch.replace(Some(ResizeWatch::new(&[], sized)));
        }
        let border_box = web::ResizeObserverOptions::new();
        border_box.set_box(web::ResizeObserverBoxOptions::BorderBox);
        if let Some(watch) = &*self.rows_watch.borrow() {
            watch.observer().observe_with_options(row, &border_box);
        }
    }

    fn unobserve(&self, row: &Element) {
        self.waiting.borrow_mut().retain(|waiting| waiting != row);
        if let Some(watch) = &*self.rows_watch.borrow() {
            watch.observer().unobserve(row);
        }
    }

    fn rows_resized(&self, entries: &[ResizeObserverEntry]) {
        self.delivering.set(true);
        self.in_batch.set(true);
        self.batch_changed.set(false);
        for entry in entries {
            let row = entry.target();
            if !row.is_connected() {
                self.unobserve(&row);
                self.elements.borrow_mut().retain(|_, known| *known != row);
                continue;
            }
            let Some(index) = index_of(&row) else { continue };
            let size = entry.border_box_size().get(0).dyn_into::<ResizeObserverSize>().map(|size| size.block_size());
            let size = size.map(|size| (size + 0.5).floor()).unwrap_or_else(|_| offset_height(&row));
            self.resize_item(index, size);
        }
        self.in_batch.set(false);
        if self.batch_changed.get() {
            (self.on_change)();
            let me = self.me.clone();
            view::queue_microtask(move || {
                // Still before the browser looks for further changes of size.
                view::flush();
                if let Some(core) = me.upgrade() {
                    core.retry_clamped();
                    core.drop_disconnected();
                    core.delivering.set(false);
                }
            });
        } else {
            self.delivering.set(false);
        }
    }

    fn drop_disconnected(&self) {
        let gone: Vec<Element> = self.elements.borrow().values().filter(|row| !row.is_connected()).cloned().collect();
        for row in &gone {
            self.unobserve(row);
        }
        self.elements.borrow_mut().retain(|_, row| row.is_connected());
    }

    /// Told of every row as it comes (`Some`) and goes.
    pub fn measure_element(&self, row: Option<Element>) {
        let Some(row) = row else {
            self.drop_disconnected();
            let later = self.handler(|core, ()| core.drop_disconnected());
            return view::queue_microtask(move || later(()));
        };
        let Some(index) = index_of(&row).filter(|index| *index < self.options.borrow().count) else { return };
        let before = self.elements.borrow().get(&index).cloned();
        if before.as_ref() != Some(&row) {
            if let Some(before) = before {
                self.unobserve(&before);
            }
            // The same element under another number is measured anew.
            let moved = self.elements.borrow().values().any(|known| *known == row);
            if moved {
                self.elements.borrow_mut().retain(|_, known| *known != row);
                self.unobserve(&row);
            }
            self.observe(&row);
            self.elements.borrow_mut().insert(index, row.clone());
        }
        if row.is_connected() && !self.is_scrolling.get() {
            let known = self.sizes.borrow().get(&index).copied();
            self.resize_item(index, known.unwrap_or_else(|| offset_height(&row)));
        }
    }

    fn resize_item(&self, index: usize, size: f64) {
        self.measure_layout();
        let Some(row) = self.layout.borrow().get(index).copied() else { return };
        let is_first_measure = !self.sizes.borrow().contains_key(&index);
        let delta = size - row.size;
        if delta == 0.0 {
            return;
        }
        let offset = self.offset.get();
        let is_above = if is_first_measure {
            row.start < offset
        } else {
            row.end <= offset && !self.backward.get()
        };
        self.sizes.borrow_mut().insert(index, size);
        self.built.set(self.built.get().min(index));
        if is_above {
            let target = offset + delta;
            let max = self.element_max().unwrap_or(0.0);
            self.clamped.set((target > max + 0.5).then_some(Clamped { target, max_at_write: max }));
            self.write_offset(target);
            self.offset.set(target.max(0.0));
        }
        if self.in_batch.get() {
            self.batch_changed.set(true);
        } else {
            (self.on_change)();
        }
    }
}

fn index_of(row: &Element) -> Option<usize> {
    row.get_attribute("data-index")?.parse().ok()
}

fn offset_height(row: &Element) -> f64 {
    f64::from(row.unchecked_ref::<HtmlElement>().offset_height())
}
