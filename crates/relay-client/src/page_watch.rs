//! Watches that the window shows the interface, and decides what to do when
//! it does not: load it again, and then offer a way out that does not need it.
//!
//! The reason is Relay 2.0.9. Its interface failed at start and the window
//! stayed empty. The updater runs in the program and would have found the
//! fixed version, but the button to install it was in the empty window.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

/// How long the interface may take to appear. A slow PC that just started
/// needs time; nothing is lost by waiting, since it can still come up later.
const APPEAR: Duration = Duration::from_secs(60);
/// When a part of the interface already reported a fault.
const APPEAR_AFTER_FAULT: Duration = Duration::from_secs(20);
/// An interface that was there and is gone again.
const GONE: Duration = Duration::from_secs(4);
/// How many times the interface is loaded again before asking the person.
const RELOADS: usize = 2;
/// The new window has the previous one to go back to, so nobody has to look at
/// an empty window for minutes: this long, and one new loading if it was there.
const APPEAR_NEW: Duration = Duration::from_secs(30);
/// Before that the browser itself has to start, which says nothing about the
/// window: WebView2's first start on a slow disk took over 30 seconds.
const BROWSER_START: Duration = Duration::from_secs(90);
const RELOADS_WITHIN: Duration = Duration::from_secs(600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    Loading,
    Up,
    Down,
    Fault,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum UpdateStep {
    /// Online updates are not part of this build.
    #[default]
    None,
    Check,
    Newest,
    Working(String),
    Download(String),
    Install(String),
    Failed(String),
}

static EVENTS: Mutex<Vec<Event>> = Mutex::new(Vec::new());
static UPDATE: Mutex<UpdateStep> = Mutex::new(UpdateStep::None);

/// The page said something about itself (see `page_health.js`).
pub(crate) fn report(event: Event) {
    match event {
        Event::Up => crate::client_log::interface_up(),
        Event::Loading => log_line!("start", "the page is being loaded"),
        _ => {}
    }
    if let Ok(mut events) = EVENTS.lock() {
        // Without a window nobody takes them.
        if events.len() < 64 {
            events.push(event);
        }
    }
}

pub(crate) fn set_update(step: UpdateStep) {
    if let Ok(mut current) = UPDATE.lock() {
        if *current != step {
            *current = step;
        }
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn update_step() -> UpdateStep {
    UPDATE.lock().map(|step| step.clone()).unwrap_or_default()
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn take_events() -> Vec<Event> {
    EVENTS.lock().map(|mut events| std::mem::take(&mut *events)).unwrap_or_default()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    Wait,
    /// Load the interface again.
    Reload,
    /// Show the recovery screen.
    Recover,
    /// The new window does not work here: show the previous one.
    GoBack,
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub(crate) struct Watch {
    /// Time the interface has been missing while the window was running. A
    /// window hidden in the notification area gets no turns, and that time
    /// must not count against the page.
    missing: Duration,
    allowed: Duration,
    up: bool,
    /// The new window is shown (see `window_choice`).
    new_window: bool,
    /// The browser has begun to load the page (its first script said so).
    loading: bool,
    /// It was up since it was last loaded.
    came_up: bool,
    last_turn: Option<Instant>,
    reloads: Vec<Instant>,
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
impl Watch {
    pub(crate) fn new() -> Self {
        Self {
            missing: Duration::ZERO,
            allowed: APPEAR,
            up: false,
            new_window: false,
            loading: false,
            came_up: false,
            last_turn: None,
            reloads: Vec::new(),
        }
    }

    pub(crate) fn up(&self) -> bool {
        self.up
    }

    fn begin(&mut self, allowed: Duration) {
        self.up = false;
        self.missing = Duration::ZERO;
        self.allowed = match (self.new_window, self.loading) {
            (true, true) => allowed.min(APPEAR_NEW),
            (true, false) => BROWSER_START,
            (false, _) => allowed,
        };
    }

    /// Which window is shown. Another one starts afresh.
    pub(crate) fn shows(&mut self, new_window: bool) {
        if self.new_window != new_window {
            self.new_window = new_window;
            self.came_up = false;
            self.again();
        }
    }

    /// Closing Relay now means that the person gave up on an empty window.
    pub(crate) fn closed_while_empty(&self) -> bool {
        self.new_window && self.loading && !self.up && self.missing >= Duration::from_secs(5)
    }

    pub(crate) fn event(&mut self, event: Event) {
        match event {
            Event::Loading => {
                self.loading = true;
                self.came_up = false;
                self.begin(APPEAR);
            }
            Event::Up => {
                self.up = true;
                self.came_up = true;
            }
            Event::Down => self.begin(GONE),
            Event::Fault if !self.up => self.allowed = self.allowed.min(self.missing + APPEAR_AFTER_FAULT),
            Event::Fault => {}
        }
    }

    pub(crate) fn turn(&mut self, now: Instant) -> Next {
        let passed = self.last_turn.map_or(Duration::ZERO, |last| now.saturating_duration_since(last));
        self.last_turn = Some(now);
        if self.up {
            return Next::Wait;
        }
        self.missing += passed.min(Duration::from_secs(2));
        if self.missing < self.allowed {
            return Next::Wait;
        }
        self.reload(now)
    }

    /// The interface has to be loaded again, for example after its browser
    /// process ended.
    pub(crate) fn reload(&mut self, now: Instant) -> Next {
        self.reloads.retain(|at| now.saturating_duration_since(*at) < RELOADS_WITHIN);
        let came_up = std::mem::take(&mut self.came_up);
        self.loading = false;
        self.begin(APPEAR);
        if self.new_window && (!came_up || !self.reloads.is_empty()) {
            self.reloads.clear();
            return Next::GoBack;
        }
        if self.reloads.len() >= RELOADS {
            return Next::Recover;
        }
        self.reloads.push(now);
        Next::Reload
    }

    /// The person asked for another try.
    pub(crate) fn again(&mut self) {
        self.reloads.clear();
        self.loading = false;
        self.begin(APPEAR);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(watch: &mut Watch, now: &mut Instant, seconds: u64) -> Vec<(u64, Next)> {
        (1..=seconds)
            .filter_map(|second| {
                *now += Duration::from_secs(1);
                let next = watch.turn(*now);
                (next != Next::Wait).then_some((second, next))
            })
            .collect()
    }

    #[test]
    fn an_empty_window_is_loaded_again_and_then_offers_a_way_out() {
        let mut now = Instant::now();
        let mut watch = Watch::new();
        watch.turn(now);
        assert_eq!(
            run(&mut watch, &mut now, 185),
            [(60, Next::Reload), (120, Next::Reload), (180, Next::Recover)]
        );
        // The person tries again and it works.
        watch.again();
        watch.event(Event::Loading);
        assert_eq!(run(&mut watch, &mut now, 30), []);
        watch.event(Event::Up);
        assert_eq!(run(&mut watch, &mut now, 5000), []);
    }

    #[test]
    fn a_reported_fault_shortens_the_wait_and_a_working_page_ignores_it() {
        let mut now = Instant::now();
        let mut watch = Watch::new();
        watch.turn(now);
        assert_eq!(run(&mut watch, &mut now, 5), []);
        watch.event(Event::Fault);
        assert_eq!(run(&mut watch, &mut now, 21), [(20, Next::Reload)]);
        watch.event(Event::Up);
        watch.event(Event::Fault);
        assert_eq!(run(&mut watch, &mut now, 600), []);
    }

    #[test]
    fn an_interface_that_disappears_comes_back() {
        let mut now = Instant::now();
        let mut watch = Watch::new();
        watch.turn(now);
        watch.event(Event::Up);
        run(&mut watch, &mut now, 100);
        watch.event(Event::Down);
        assert_eq!(run(&mut watch, &mut now, 10), [(4, Next::Reload)]);
    }

    #[test]
    fn a_failure_screen_leads_to_a_way_out_within_seconds() {
        let mut now = Instant::now();
        let mut watch = Watch::new();
        watch.turn(now);
        for next in [Next::Reload, Next::Reload, Next::Recover] {
            watch.event(Event::Loading);
            watch.event(Event::Fault);
            watch.event(Event::Down);
            assert_eq!(run(&mut watch, &mut now, 4), [(4, next)]);
        }
    }

    #[test]
    fn a_new_window_that_does_not_come_up_gives_way_to_the_previous_one() {
        let mut now = Instant::now();
        let mut watch = Watch::new();
        watch.shows(true);
        watch.turn(now);
        assert!(!watch.closed_while_empty());
        // The time the browser takes to start does not count.
        assert_eq!(run(&mut watch, &mut now, 80), []);
        assert!(!watch.closed_while_empty());
        watch.event(Event::Loading);
        assert_eq!(run(&mut watch, &mut now, 30), [(30, Next::GoBack)]);
        // The previous one then has its own time and its own tries.
        watch.shows(false);
        assert_eq!(run(&mut watch, &mut now, 60), [(60, Next::Reload)]);
        // A browser that never gets to the page.
        watch.shows(true);
        assert_eq!(run(&mut watch, &mut now, 90), [(90, Next::GoBack)]);
        watch.shows(false);
        // At once when the page itself says that it failed.
        watch.shows(true);
        watch.event(Event::Loading);
        watch.event(Event::Fault);
        watch.event(Event::Down);
        assert_eq!(run(&mut watch, &mut now, 4), [(4, Next::GoBack)]);
    }

    #[test]
    fn a_new_window_that_was_there_is_loaded_again_once() {
        let mut now = Instant::now();
        let mut watch = Watch::new();
        watch.shows(true);
        watch.turn(now);
        for next in [Next::Reload, Next::GoBack] {
            watch.event(Event::Loading);
            watch.event(Event::Up);
            assert_eq!(run(&mut watch, &mut now, 60), []);
            watch.event(Event::Down);
            assert_eq!(run(&mut watch, &mut now, 4), [(4, next)]);
        }
        // Two faults on different days are not a window that does not work.
        watch.shows(false);
        watch.shows(true);
        for _ in 0..3 {
            watch.event(Event::Loading);
            watch.event(Event::Up);
            run(&mut watch, &mut now, 700);
            watch.event(Event::Down);
            assert_eq!(run(&mut watch, &mut now, 4), [(4, Next::Reload)]);
        }
    }

    #[test]
    fn closing_an_empty_new_window_counts_but_closing_a_working_one_does_not() {
        let mut now = Instant::now();
        let mut watch = Watch::new();
        watch.shows(true);
        watch.turn(now);
        watch.event(Event::Loading);
        run(&mut watch, &mut now, 6);
        assert!(watch.closed_while_empty());
        watch.event(Event::Up);
        assert!(!watch.closed_while_empty());
        watch.shows(false);
        run(&mut watch, &mut now, 6);
        assert!(!watch.closed_while_empty());
    }

    #[test]
    fn time_in_the_notification_area_does_not_count() {
        let mut now = Instant::now();
        let mut watch = Watch::new();
        watch.turn(now);
        now += Duration::from_secs(3600);
        assert_eq!(watch.turn(now), Next::Wait);
        assert_eq!(run(&mut watch, &mut now, 57), []);
    }
}
