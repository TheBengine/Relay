//! Keeping the connections alive while the phone sleeps and moves between
//! networks. The app says when something happened; each connection's thread
//! looks here on its next turn.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

static CHANGED: AtomicU64 = AtomicU64::new(0);
static LOOK: AtomicU64 = AtomicU64::new(0);
static RESTING: AtomicBool = AtomicBool::new(false);

/// How long a connection may be silent before it is asked for a sign of life:
/// in use, and while nobody looks at Relay.
const SILENT: Duration = Duration::from_secs(6);
const SILENT_AT_REST: Duration = Duration::from_secs(240);

/// The phone is on another network: what was open before is of no use.
pub(crate) fn changed() {
    // The helper cannot see it either, and the connections go through it.
    let told = std::thread::Builder::new().name("relay-network-change".into()).spawn(|| {
        crate::iroh_route::network_changed();
        CHANGED.fetch_add(1, Ordering::AcqRel);
    });
    if told.is_err() {
        CHANGED.fetch_add(1, Ordering::AcqRel);
    }
}

/// The phone was asleep, or Relay came to the front: are they still there?
pub(crate) fn look() {
    LOOK.fetch_add(1, Ordering::AcqRel);
}

/// Nobody looks at Relay and there is no call: save the battery.
pub(crate) fn resting() -> bool {
    RESTING.load(Ordering::Relaxed)
}

pub(crate) fn rest(rest: bool) {
    RESTING.store(rest, Ordering::Relaxed);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum News {
    Nothing,
    Look,
    Changed,
}

/// What one thread has already heard of.
pub(crate) struct Way {
    changed: u64,
    look: u64,
}

impl Way {
    pub(crate) fn new() -> Self {
        Self { changed: CHANGED.load(Ordering::Acquire), look: LOOK.load(Ordering::Acquire) }
    }

    pub(crate) fn news(&mut self) -> News {
        let now = Self::new();
        let changed = now.changed != self.changed;
        let look = now.look != self.look;
        *self = now;
        match (changed, look) {
            (true, _) => News::Changed,
            (_, true) => News::Look,
            _ => News::Nothing,
        }
    }
}

/// Fits the heartbeat of an event connection to the phone. It probes after
/// `SILENT` and gives up as long after that; here the moment to probe is
/// moved, and the time to answer stays the same. True: leave it alone now.
pub(crate) fn leave_alone(news: News, last_reply: &mut Instant, ping_sent: &mut bool) -> bool {
    if *ping_sent && news == News::Nothing {
        return false;
    }
    let limit = if resting() { SILENT_AT_REST } else { SILENT };
    if news == News::Nothing && last_reply.elapsed() < limit {
        return true;
    }
    *ping_sent = false;
    *last_reply = Instant::now().checked_sub(SILENT).unwrap_or(*last_reply);
    false
}

/// Something arrived while the phone sleeps: keep it awake until it is read.
pub(crate) fn stay_awake() {
    static ASKED: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    if crate::web_shell::window::focused() {
        return;
    }
    let mut asked = ASKED.lock().unwrap_or_else(|held| held.into_inner());
    if asked.is_none_or(|at| at.elapsed() > Duration::from_secs(3)) {
        *asked = Some(Instant::now());
        super::tell("awake", serde_json::Value::Null);
    }
}
