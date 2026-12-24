//! Keeps every saved login connected: which servers to reopen, when to try
//! again, and what the page is told meanwhile. No I/O here; `Core` sends the
//! commands and reports how they ended.

use crate::network::Reopen;
use std::collections::BTreeMap;

/// How long the page's sign-in waits for servers that have not answered yet.
pub(super) const GREETING_WAIT_MS: u64 = 2_500;
/// How long it waits for the server on this PC, which starts together with
/// Relay. A page let in before that loses the picture it kept from last time
/// (a server without channels takes its place), and starts over a moment later.
pub(super) const OWN_SERVER_WAIT_MS: u64 = 10_000;
/// A connection that comes back sooner than this is not worth a notice.
const NOTICE_AFTER_MS: u64 = 3_000;

#[derive(Clone, Debug, PartialEq, Eq)]
enum State {
    /// Waiting for its next try. `failures` counts the ones before it.
    Due { at: u64, failures: u32 },
    /// `Command::Reopen` is under way.
    Trying { failures: u32 },
    /// Connected in this run. Relay's core reconnects it from here on.
    Open,
    /// The community moved; opening it follows the move.
    Moved,
    /// No usable login on this PC.
    SignIn,
}

/// What the page shows about a server that is not connected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Problem {
    /// Not reachable. Relay keeps trying.
    Away,
    /// Reachable, but Relay refuses to open it, for this reason. Tried again
    /// now and then.
    Refused(String),
    /// The login ended; the person has to sign in.
    SignIn,
}

#[derive(Clone, Debug)]
struct Entry {
    server_id: String,
    state: State,
    problem: Option<(Problem, u64)>,
}

/// What to answer a page that signs in to the bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Greeting {
    Wait,
    /// READY, with the servers that are connected and placeholders for the
    /// others.
    Ready,
    /// No login works here: the page shows its sign-in screen.
    SignIn,
}

/// The servers with a saved login, by address.
#[derive(Default)]
pub(super) struct Keeper {
    entries: BTreeMap<String, Entry>,
    /// Relay's core is starting the server on this PC. Reopening its login
    /// fails at once until then.
    own_starting: bool,
    /// Problems the page was last told about.
    told: (Vec<(String, Problem)>, Vec<String>),
}

fn pause_ms(failures: u32) -> u64 {
    (1_000u64 << failures.min(6)).min(60_000)
}

impl Keeper {
    /// Reopen this saved login now, and again until it works. Does nothing
    /// when it is kept already, unless its login had ended.
    pub(super) fn keep(&mut self, url: &str, server_id: &str, now: u64) {
        let entry = self.entries.entry(url.to_owned()).or_insert_with(|| Entry {
            server_id: server_id.to_owned(),
            state: State::SignIn,
            problem: None,
        });
        if entry.state == State::SignIn {
            entry.state = State::Due {
                at: now,
                failures: 0,
            };
            entry.problem = None;
        }
    }

    pub(super) fn own_starts(&mut self, starting: bool) {
        self.own_starting = starting;
    }

    /// It runs now: its login is new again, and not left to the end of a pause.
    pub(super) fn own_started(&mut self, now: u64) {
        self.own_starting = false;
        for (url, entry) in &mut self.entries {
            if !crate::local_host::is_local_url(url) {
                continue;
            }
            match &mut entry.state {
                State::Due { at, failures } => (*at, *failures) = ((*at).min(now), 0),
                State::Trying { failures } => *failures = 0,
                _ => {}
            }
        }
    }

    /// The addresses that are signed in right now, from Relay's core. A server
    /// that was closed there is opened again when its login is still saved.
    pub(super) fn reconcile(&mut self, open: &[&str], has_login: impl Fn(&str) -> bool, now: u64) {
        self.entries.retain(|url, entry| {
            if entry.state != State::Open || open.contains(&url.as_str()) {
                return true;
            }
            entry.state = State::Due {
                at: now + 2_000,
                failures: 0,
            };
            has_login(url)
        });
    }

    /// The person removed this server or signed out of it.
    pub(super) fn drop(&mut self, url: &str) {
        self.entries.remove(url);
    }

    /// The network worker was replaced: nothing is connected any more.
    pub(super) fn restart(&mut self, now: u64) {
        for entry in self.entries.values_mut() {
            if entry.state != State::SignIn {
                entry.state = State::Due {
                    at: now,
                    failures: 0,
                };
            }
        }
    }

    /// The logins to reopen now, with the server id each belongs to.
    pub(super) fn due(&self, now: u64) -> Vec<(String, String)> {
        self.entries
            .iter()
            .filter(|(_, e)| matches!(e.state, State::Due { at, .. } if at <= now))
            .map(|(url, e)| (url.clone(), e.server_id.clone()))
            .collect()
    }

    pub(super) fn trying(&mut self, url: &str) {
        if let Some(entry) = self.entries.get_mut(url) {
            if let State::Due { failures, .. } = entry.state {
                entry.state = State::Trying { failures };
            }
        }
    }

    /// Try soon instead of at the end of the pause: the person asked for this
    /// server.
    pub(super) fn hurry(&mut self, server_id: &str, now: u64) {
        for entry in self.entries.values_mut() {
            if let State::Due { at, .. } = &mut entry.state {
                if entry.server_id == server_id {
                    *at = (*at).min(now);
                }
            }
        }
    }

    pub(super) fn reopened(&mut self, url: &str, outcome: &Reopen, now: u64) {
        let Some(entry) = self.entries.get_mut(url) else {
            return;
        };
        let failures = match entry.state {
            State::Trying { failures } => failures,
            // It connected another way before this answer came.
            State::Open => return,
            _ => 0,
        };
        let problem = match outcome {
            Reopen::Open => {
                entry.state = State::Open;
                entry.problem = None;
                return;
            }
            Reopen::Moved => {
                entry.state = State::Moved;
                entry.problem = None;
                return;
            }
            Reopen::SignIn => {
                entry.state = State::SignIn;
                Problem::SignIn
            }
            Reopen::Failed(error) => {
                let away = crate::network::is_connection_error(error)
                    || error == crate::host_route::UNAVAILABLE;
                entry.state = State::Due {
                    // An identity that does not match will not fix itself in
                    // seconds; a server that is away may.
                    at: now + if away { pause_ms(failures) } else { 60_000 },
                    failures: failures.saturating_add(1),
                };
                if away {
                    Problem::Away
                } else {
                    Problem::Refused(error.clone())
                }
            }
        };
        entry.note(problem, now);
    }

    /// Connected: by a sign-in, a switch or a reopened login.
    pub(super) fn connected(&mut self, url: &str, server_id: &str) {
        self.entries.insert(
            url.to_owned(),
            Entry {
                server_id: server_id.to_owned(),
                state: State::Open,
                problem: None,
            },
        );
    }

    /// Relay's core lost (or got back) a connected server.
    pub(super) fn status(
        &mut self,
        url: &str,
        status: &crate::network::ConnectionStatus,
        now: u64,
    ) {
        use crate::network::ConnectionStatus::*;
        let Some(entry) = self.entries.get_mut(url) else {
            return;
        };
        match status {
            Connected => {
                entry.state = State::Open;
                entry.problem = None;
            }
            Reconnecting | Offline => entry.note(Problem::Away, now),
            SignInRequired => {
                entry.state = State::SignIn;
                entry.note(Problem::SignIn, now);
            }
        }
    }

    pub(super) fn moved(&mut self, old: &str, url: &str, server_id: &str) {
        self.entries.remove(old);
        self.connected(url, server_id);
    }

    pub(super) fn is_open(&self, server_id: &str) -> bool {
        self.entries
            .values()
            .any(|e| e.server_id == server_id && e.state == State::Open)
    }

    pub(super) fn is_away(&self, url: &str) -> bool {
        self.entries.get(url).is_some_and(|e| {
            e.problem
                .as_ref()
                .is_some_and(|(p, _)| *p != Problem::SignIn)
        })
    }

    /// Still on its first try in this run.
    pub(super) fn is_new(&self, url: &str) -> bool {
        self.entries.get(url).is_some_and(|e| {
            matches!(
                e.state,
                State::Due { failures: 0, .. } | State::Trying { failures: 0 }
            )
        })
    }

    /// A server on another PC has not answered its first try, or is open and
    /// could be put in use.
    pub(super) fn others_pending(&self) -> bool {
        self.entries.iter().any(|(url, e)| {
            !crate::local_host::is_local_url(url) && (self.is_new(url) || e.state == State::Open)
        })
    }

    pub(super) fn problem(&self, url: &str) -> Option<&Problem> {
        self.entries.get(url)?.problem.as_ref().map(|(p, _)| p)
    }

    /// A server to put in use when none is: `wanted` in this order, then any.
    /// With a `call`, only the call's own server: opening another one would
    /// leave the call, or get in the way of joining it again.
    pub(super) fn next_active(
        &self,
        call: Option<&str>,
        wanted: &[Option<&str>],
    ) -> Option<String> {
        if let Some(call) = call {
            return self.is_open(call).then(|| call.to_owned());
        }
        wanted
            .iter()
            .flatten()
            .find(|id| self.is_open(id))
            .map(|id| (*id).to_owned())
            .or_else(|| {
                self.entries
                    .values()
                    .find(|e| e.state == State::Open)
                    .map(|e| e.server_id.clone())
            })
    }

    /// A server that moved while nothing else is connected must be followed.
    pub(super) fn next_moved(&self) -> Option<(String, String)> {
        self.entries
            .iter()
            .find(|(_, e)| e.state == State::Moved)
            .map(|(url, e)| (url.clone(), e.server_id.clone()))
    }

    /// `active`: a server is in use. `waited`: since the page asked.
    pub(super) fn greeting(&self, servers: usize, active: bool, waited: u64) -> Greeting {
        let first = self.entries.keys().any(|url| self.is_new(url));
        let hope = self.entries.values().any(|e| e.state != State::SignIn);
        if servers > 0 && active && !first {
            return Greeting::Ready;
        }
        let own_starts = servers == 0
            && self.entries.iter().any(|(url, e)| {
                crate::local_host::is_local_url(url)
                    && (self.is_new(url) || self.own_starting && e.state != State::SignIn)
            });
        let limit = if own_starts { OWN_SERVER_WAIT_MS } else { GREETING_WAIT_MS };
        if hope && waited < limit && (first || servers > 0 || own_starts) {
            return Greeting::Wait;
        }
        if servers > 0 || hope {
            Greeting::Ready
        } else {
            Greeting::SignIn
        }
    }

    /// The problems the page should show, when they changed since last time.
    pub(super) fn news(&mut self, now: u64) -> bool {
        let current = (self.problems(now), self.connecting(now));
        if current == self.told {
            return false;
        }
        self.told = current;
        true
    }

    /// Servers that are not connected, by address.
    pub(super) fn problems(&self, now: u64) -> Vec<(String, Problem)> {
        self.entries
            .iter()
            .filter_map(|(url, e)| {
                let (problem, since) = e.problem.as_ref()?;
                if self.own_starting && crate::local_host::is_local_url(url) {
                    return None; // On its way, which `connecting` says.
                }
                let shown =
                    *problem == Problem::SignIn || now.saturating_sub(*since) >= NOTICE_AFTER_MS;
                shown.then(|| (url.clone(), problem.clone()))
            })
            .collect()
    }

    /// Servers on their way, by address: not connected, and nothing wrong yet.
    pub(super) fn connecting(&self, now: u64) -> Vec<String> {
        let problems = self.problems(now);
        self.entries
            .iter()
            .filter(|(url, e)| e.state != State::Open && !problems.iter().any(|(p, _)| p == *url))
            .map(|(url, _)| url.clone())
            .collect()
    }

    /// Whether this address has a login that is kept connected, or had one
    /// that ended in this run.
    pub(super) fn knows(&self, url: &str) -> bool {
        self.entries.contains_key(url)
    }

    pub(super) fn server_id(&self, url: &str) -> Option<&str> {
        self.entries.get(url).map(|e| e.server_id.as_str())
    }
}

impl Entry {
    /// Keeps the time the problem began while it only repeats or changes.
    fn note(&mut self, problem: Problem, now: u64) {
        let since = self.problem.as_ref().map_or(now, |(_, since)| *since);
        self.problem = Some((problem, since));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::ConnectionStatus;

    const A: &str = "https://a.example";
    const B: &str = "https://b.example";
    const AWAY: &str = crate::network::SERVER_UNREACHABLE;

    fn two() -> Keeper {
        let mut keeper = Keeper::default();
        keeper.keep(A, "a", 0);
        keeper.keep(B, "b", 0);
        for (url, _) in keeper.due(0) {
            keeper.trying(&url);
        }
        keeper
    }

    #[test]
    fn a_server_that_is_away_is_tried_again_with_growing_pauses_and_never_given_up() {
        let mut keeper = two();
        let mut now = 0;
        let mut pauses = Vec::new();
        for _ in 0..9 {
            keeper.reopened(A, &Reopen::Failed(AWAY.into()), now);
            let mut next = now;
            while keeper.due(next).is_empty() {
                next += 500;
            }
            pauses.push(next - now);
            now = next;
            keeper.trying(A);
        }
        assert_eq!(pauses[..3], [1_000, 2_000, 4_000]);
        assert_eq!(pauses[8], 60_000);
        keeper.reopened(A, &Reopen::Open, now);
        assert!(keeper.is_open("a"));
        assert!(keeper.due(now + 1_000_000).is_empty());
    }

    #[test]
    fn a_running_call_keeps_its_server_from_being_replaced_by_another() {
        let mut keeper = two();
        keeper.reopened(B, &Reopen::Open, 100);
        let home = [Some("a"), Some("b")];
        assert_eq!(keeper.next_active(None, &home).as_deref(), Some("b"));
        // The call's server is away for a moment: wait for it.
        assert_eq!(keeper.next_active(Some("a"), &home), None);
        keeper.reopened(A, &Reopen::Open, 200);
        assert_eq!(keeper.next_active(Some("a"), &home).as_deref(), Some("a"));
        assert_eq!(keeper.next_active(Some("b"), &home).as_deref(), Some("b"));
    }

    #[test]
    fn a_page_waits_for_the_first_answers_but_not_for_a_server_that_is_away() {
        let mut keeper = two();
        assert_eq!(keeper.greeting(0, false, 0), Greeting::Wait);
        keeper.reopened(A, &Reopen::Open, 200);
        // The other one may answer any moment.
        assert_eq!(keeper.greeting(1, true, 300), Greeting::Wait);
        assert_eq!(keeper.greeting(1, true, GREETING_WAIT_MS), Greeting::Ready);
        keeper.reopened(B, &Reopen::Failed(AWAY.into()), 400);
        assert_eq!(keeper.greeting(1, true, 500), Greeting::Ready);
    }

    #[test]
    fn a_page_waits_longer_for_the_server_that_starts_on_this_pc() {
        const OWN: &str = "http://127.0.0.1:4580";
        let mut keeper = two();
        keeper.keep(OWN, "own", 0);
        assert_eq!(keeper.greeting(0, false, GREETING_WAIT_MS), Greeting::Wait);
        assert_eq!(keeper.greeting(0, false, OWN_SERVER_WAIT_MS), Greeting::Ready);
        assert!(keeper.others_pending());
        // With another server there is something to show.
        keeper.reopened(A, &Reopen::Open, 100);
        assert_eq!(keeper.greeting(1, true, GREETING_WAIT_MS), Greeting::Ready);
        let mut keeper = Keeper::default();
        keeper.keep(OWN, "own", 0);
        keeper.reopened(OWN, &Reopen::Failed(AWAY.into()), 10);
        assert!(!keeper.others_pending());
        assert_eq!(keeper.greeting(0, false, 20), Greeting::Ready);
        assert_eq!(keeper.problems(60_000).len(), 1);
        // Another server was open last: this one starts after its first try.
        keeper.own_starts(true);
        assert!(keeper.problems(60_000).is_empty());
        assert_eq!(keeper.connecting(60_000), [OWN]);
        assert_eq!(keeper.greeting(0, false, GREETING_WAIT_MS), Greeting::Wait);
        assert_eq!(keeper.greeting(0, false, OWN_SERVER_WAIT_MS), Greeting::Ready);
        keeper.own_starts(false);
        assert_eq!(keeper.greeting(0, false, 20), Greeting::Ready);
        keeper.own_starts(true);
        keeper.own_started(700);
        assert_eq!(keeper.due(700).len(), 1);
        assert_eq!(keeper.greeting(0, false, GREETING_WAIT_MS), Greeting::Wait);
    }

    #[test]
    fn a_start_without_a_network_opens_the_app_instead_of_the_sign_in_screen() {
        let mut keeper = two();
        assert_eq!(keeper.greeting(0, false, GREETING_WAIT_MS), Greeting::Ready);
        for url in [A, B] {
            keeper.reopened(url, &Reopen::Failed(AWAY.into()), 10);
        }
        assert_eq!(keeper.greeting(0, false, 20), Greeting::Ready);
    }

    #[test]
    fn the_sign_in_screen_comes_when_no_login_is_left() {
        assert_eq!(Keeper::default().greeting(0, false, 0), Greeting::SignIn);
        let mut keeper = two();
        for url in [A, B] {
            keeper.reopened(url, &Reopen::SignIn, 10);
        }
        assert_eq!(keeper.greeting(0, false, 0), Greeting::SignIn);
        // A sign-in on that screen counts at once.
        keeper.connected(A, "a");
        assert_eq!(keeper.greeting(1, true, 0), Greeting::Ready);
    }

    #[test]
    fn a_short_loss_is_not_reported_and_an_ended_login_is_at_once() {
        let mut keeper = two();
        keeper.reopened(A, &Reopen::Open, 0);
        keeper.reopened(B, &Reopen::Open, 0);
        keeper.status(A, &ConnectionStatus::Reconnecting, 1_000);
        assert!(!keeper.news(2_000));
        keeper.status(A, &ConnectionStatus::Connected, 2_500);
        assert!(!keeper.news(9_000));
        keeper.status(A, &ConnectionStatus::Reconnecting, 10_000);
        keeper.status(A, &ConnectionStatus::Reconnecting, 12_000);
        assert!(keeper.news(13_000));
        assert!(!keeper.news(14_000));
        assert_eq!(keeper.problems(14_000), [(A.to_owned(), Problem::Away)]);
        keeper.status(B, &ConnectionStatus::SignInRequired, 15_000);
        assert!(keeper.news(15_000));
        assert_eq!(keeper.problem(B), Some(&Problem::SignIn));
        assert!(!keeper.is_open("b"));
    }

    #[test]
    fn a_closed_server_is_reopened_only_while_its_login_is_saved() {
        let mut keeper = two();
        keeper.connected(A, "a");
        keeper.connected(B, "b");
        keeper.reconcile(&[A, B], |_| false, 0);
        assert!(keeper.is_open("a") && keeper.is_open("b"));
        // This PC's server stopped; the other one was signed out of.
        keeper.reconcile(&[], |url| url == A, 0);
        assert_eq!(keeper.due(2_000), [(A.to_owned(), "a".to_owned())]);
        assert!(keeper.server_id(B).is_none());
    }

    #[test]
    fn an_answer_that_comes_after_a_sign_in_changes_nothing() {
        let mut keeper = two();
        keeper.connected(A, "a");
        keeper.reopened(A, &Reopen::Failed(AWAY.into()), 10);
        assert!(keeper.is_open("a"));
        assert!(keeper.problem(A).is_none());
    }
}
