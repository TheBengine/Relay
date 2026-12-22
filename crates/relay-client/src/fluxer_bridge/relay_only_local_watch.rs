//! Starts this PC's own server again when it crashed. Before this, friends
//! were cut off until the owner noticed and restarted Relay.
//!
//! A server that was stopped on purpose, here, in Setup or by its own
//! command, removes `server-runtime.json` as its last act. Only a server that
//! ended without doing so is started again.

use super::super::Core;
use crate::network::{Command, Update};
use std::{
    cell::RefCell,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

const EVERY: Duration = Duration::from_secs(10);
/// Looks in a row without an answer. A busy PC may miss one.
const MISSES: u32 = 2;
const RESTARTS: usize = 3;
const RESTARTS_WITHIN: Duration = Duration::from_secs(30 * 60);

#[derive(Default)]
struct Watch {
    /// The server on this PC was started, or found running, in this run.
    hosting: bool,
    next: Option<Instant>,
    look: Option<mpsc::Receiver<bool>>,
    misses: u32,
    restarts: Vec<Instant>,
}

impl Watch {
    /// One finished look. True when the server should be started again.
    fn seen(&mut self, crashed: bool, now: Instant) -> bool {
        if !crashed {
            self.misses = 0;
            return false;
        }
        self.misses += 1;
        if self.misses < MISSES {
            return false;
        }
        self.misses = 0;
        self.restarts.retain(|at| now.saturating_duration_since(*at) < RESTARTS_WITHIN);
        if self.restarts.len() >= RESTARTS {
            return false;
        }
        self.restarts.push(now);
        true
    }
}

thread_local! {
    static WATCH: RefCell<Watch> = RefCell::new(Watch::default());
}

pub(super) fn on_update(update: &Update) {
    WATCH.with(|watch| {
        let mut watch = watch.borrow_mut();
        match update {
            Update::LocalReady { .. } | Update::LocalRestored { .. } | Update::IrohReady { .. } => watch.hosting = true,
            // A transferred community has its own host and its own watch.
            Update::LocalStopped | Update::HandoverHostReady { .. } => watch.hosting = false,
            _ => return,
        }
        watch.misses = 0;
    });
}

/// Nothing answers on the server's port, and it did not say goodbye.
fn crashed(data: PathBuf) -> bool {
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], 4580));
    data.join("server-runtime.json").exists()
        && std::net::TcpStream::connect_timeout(&address, Duration::from_secs(2)).is_err()
        // It may have finished closing during the attempt.
        && data.join("server-runtime.json").exists()
}

pub(super) fn tick(core: &mut Core) {
    let now = Instant::now();
    // While the connection closes for an update, the server stops too.
    let closing = core.network().closing();
    let restart = WATCH.with(|watch| {
        let mut watch = watch.borrow_mut();
        if !watch.hosting || closing {
            watch.look = None;
            return false;
        }
        if let Some(look) = &watch.look {
            let crashed = match look.try_recv() {
                Ok(crashed) => crashed,
                Err(mpsc::TryRecvError::Empty) => return false,
                Err(mpsc::TryRecvError::Disconnected) => false,
            };
            watch.look = None;
            watch.next = Some(now + EVERY);
            return watch.seen(crashed, now);
        }
        // The worker may be starting or stopping the server right now.
        if watch.next.is_some_and(|next| now < next) || core.network().update_busy() {
            return false;
        }
        let Ok(data) = crate::local_host::data_directory() else {
            return false;
        };
        let (sender, look) = mpsc::channel();
        let started = std::thread::Builder::new()
            .name("relay-local-watch".into())
            .spawn(move || {
                let _ = sender.send(crashed(data));
            });
        if started.is_ok() {
            watch.look = Some(look);
        }
        watch.next = Some(now + EVERY);
        false
    });
    if !restart {
        return;
    }
    let (Some(server), Ok(data)) = (crate::local_host::server_binary(), crate::local_host::data_directory()) else {
        return;
    };
    let Some(plan) = crate::local_host::AppHost::load(&data) else {
        return;
    };
    log_line!("server", "the server on this PC ended by itself; starting it again");
    if let Err(error) = core.network().send(Command::RestoreLocal { server, data, expected: plan.server_id }) {
        log_line!("server", "it could not be started again: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crashed_server_is_started_again_but_not_forever() {
        let mut watch = Watch::default();
        let mut now = Instant::now();
        assert!(!watch.seen(true, now));
        assert!(!watch.seen(false, now));
        assert!(!watch.seen(true, now), "one miss is not a crash");
        assert!(watch.seen(true, now));
        let mut restarts = 1;
        for _ in 0..40 {
            now += EVERY;
            restarts += usize::from(watch.seen(true, now));
        }
        assert_eq!(restarts, RESTARTS);
        now += RESTARTS_WITHIN;
        watch.seen(true, now);
        assert!(watch.seen(true, now), "later it gets new tries");
    }

    #[test]
    fn a_server_that_said_goodbye_did_not_crash() {
        let data = tempfile::tempdir().unwrap();
        assert!(!crashed(data.path().to_owned()));
    }
}
