//! The wiring between Fluxer's client (running in the `relay-web` window) and
//! Relay's core. The pure translation lives in `relay-fluxer-bridge`; this
//! module owns the `Network`, runs on one thread and is the only place where
//! the two meet.
//!
//! Each area of the UI has its own file here and registers in [`AREAS`].
//! `docs/fluxer-bridge/extension-points.md` is the contract.

// The Core API is written for the area modules, which land in their own PRs.
#![allow(dead_code)]

mod foundation;
mod guild_admin;
mod keeper;
mod media;
mod messaging;
mod people;
mod relay_only;
#[cfg(all(windows, feature = "native-rtc"))]
mod video_frames;
mod voice;

use crate::network::{Command, Network, Update};
use eframe::egui;
use relay_fluxer_bridge::engine::{Asked, Conn, Effect, Engine, Saved, Ticket};
use relay_fluxer_bridge::ids::IdMap;
use relay_fluxer_bridge::rest::{self, Target};
use relay_fluxer_bridge::{discovery, Dispatch, Request, Response};
use relay_protocol::Bootstrap;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// The headless context never runs egui frames, so only its first
// request_repaint() ever reaches the bridge; later ones wait for the loop's
// next look, up to 100 ms. Wake the bridge directly for answers of the
// connection and for fresh pixels. At most one such wake is queued.
#[derive(Clone)]
pub(crate) struct DirectWake {
    send: std::sync::Arc<dyn Fn() + Send + Sync>,
    pending: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl DirectWake {
    pub(crate) fn attach(ctx: &egui::Context, send: std::sync::Arc<dyn Fn() + Send + Sync>) -> Self {
        let signal = Self { send, pending: Default::default() };
        ctx.data_mut(|data| data.insert_temp(egui::Id::NULL, signal.clone()));
        signal
    }

    pub(crate) fn consumed(&self) {
        self.pending.store(false, std::sync::atomic::Ordering::Release);
    }
}

pub(crate) fn wake_now(ctx: &egui::Context) {
    let signal = ctx.data(|data| data.get_temp::<DirectWake>(egui::Id::NULL));
    if let Some(signal) = signal {
        if !signal.pending.swap(true, std::sync::atomic::Ordering::AcqRel) {
            (signal.send)();
        }
    } else {
        ctx.request_repaint();
    }
}

/// Only a repaint asked for at once wakes the loop, which looks by itself every
/// 100 ms anyway. egui also reports each delayed request that is shorter than
/// those before, and a countdown to a fixed time is shorter on every pass: the
/// loop would wake itself without rest until that time.
fn wake_on_repaint(ctx: &egui::Context, wake: std::sync::Arc<impl Fn() + Send + Sync + 'static>) {
    ctx.set_request_repaint_callback(move |asked| {
        if asked.delay.is_zero() {
            wake();
        }
    });
}

#[test]
fn a_countdown_to_the_next_update_check_does_not_wake_the_loop() {
    let ctx = egui::Context::default();
    let (tx, rx) = mpsc::channel();
    wake_on_repaint(&ctx, std::sync::Arc::new(move || tx.send(()).unwrap()));
    for left in (1..=30_000).rev() {
        ctx.request_repaint_after(Duration::from_millis(left));
    }
    // The check never answers: only the countdown to the next one goes on.
    for left in (1..=1_000).rev() {
        ctx.request_repaint_after(Duration::from_micros(left));
    }
    assert_eq!(rx.try_iter().count(), 0);
    ctx.request_repaint();
    assert_eq!(rx.try_iter().count(), 1);
}

#[test]
fn direct_wake_coalesces_only_until_consumed() {
    let ctx = egui::Context::default();
    let (tx, rx) = mpsc::channel();
    let signal = DirectWake::attach(&ctx, std::sync::Arc::new(move || tx.send(()).unwrap()));
    for _ in 0..60 {
        wake_now(&ctx);
        wake_now(&ctx);
        assert_eq!(rx.try_iter().count(), 1);
        signal.consumed();
    }
}

/// What a route handler returns.
pub(crate) enum Outcome {
    /// The answer is known.
    Now(Response),
    /// The answer arrives with a later `Update`. Get the ticket from
    /// [`Core::defer`] and call [`Core::complete`] when it is there.
    Later(Ticket),
    /// A binary answer that is known now. For a later one, return `Later`
    /// and call [`Core::complete_bytes`].
    #[allow(dead_code)]
    Bytes(Bytes),
}

/// The hooks of one area. Give only the ones you need:
/// `Area { name: "people", rest: people::rest, ..Area::NONE }`.
pub(crate) struct Area {
    pub name: &'static str,
    /// A request under `/api/v1`. Return `None` when the path is not yours.
    pub rest: fn(&mut Core, &Request) -> Option<Outcome>,
    /// A request under `/media`.
    pub media: fn(&mut Core, &Request) -> Option<Outcome>,
    /// Every update from Relay's core, after the foundation has seen it.
    pub on_update: fn(&mut Core, &Update),
    /// READY's `d`, once per IDENTIFY, after the foundation has filled it.
    pub ready: fn(&mut Core, &mut Value),
    /// One guild of READY, `GUILD_CREATE` or `GUILD_SYNC`. The second
    /// argument is the Relay server id.
    pub guild: fn(&mut Core, &str, &mut Value),
    /// A client gateway opcode the foundation does not handle.
    pub op: fn(&mut Core, u8, &Value) -> bool,
    /// `relay.invoke` from the page: request id, method, params. Answer with
    /// [`Core::deliver`]. Return false when the method is not yours.
    pub invoke: fn(&mut Core, u64, &str, &Value) -> bool,
    /// Called on every pass of the bridge loop, at least ten times a second,
    /// for state that does not arrive as an `Update`. Keep it cheap.
    pub tick: fn(&mut Core),
    /// Turns on the parts of the client this area serves, in the discovery
    /// document: `|features| features.gifs = true`.
    pub features: fn(&mut discovery::Features),
}

impl Area {
    pub(crate) const NONE: Area = Area {
        name: "",
        rest: |_, _| None,
        media: |_, _| None,
        on_update: |_, _| {},
        ready: |_, _| {},
        guild: |_, _, _| {},
        op: |_, _, _| false,
        invoke: |_, _, _, _| false,
        tick: |_| {},
        features: |_| {},
    };
}

/// Areas are asked in this order and the first answer wins. Every area
/// returns `None` outside its own written list of routes, so the order only
/// breaks ties. The foundation's stand-in routes come last.
pub(crate) const AREAS: &[Area] = &[
    people::AREA,
    messaging::AREA,
    guild_admin::AREA,
    voice::AREA,
    relay_only::AREA,
    foundation::AREA,
];

/// What the window sends to the bridge thread.
pub(crate) enum HostEvent {
    /// A request for the page's origin: a file, the discovery document, the
    /// API or media.
    Http {
        method: String,
        path_and_query: String,
        body: Vec<u8>,
        reply: Box<dyn FnOnce(HttpReply) + Send>,
    },
    /// The page opened a gateway connection. `sink` carries frames back.
    WsOpen {
        conn: Conn,
        sink: Box<dyn Fn(WsOut) + Send>,
    },
    WsText {
        conn: Conn,
        text: String,
    },
    WsBinary {
        conn: Conn,
        bytes: Vec<u8>,
    },
    WsClosed {
        conn: Conn,
    },
    /// The page loaded anew: every gateway connection of the old page is gone.
    WsReset,
    /// A `relay.invoke` message from the page, as JSON text.
    Invoke {
        json: String,
    },
    /// An invitation link Relay was started with, or one a second start
    /// handed over. It waits for `Core::take_invitations`.
    Invitation {
        link: String,
    },
    /// The window's recovery screen wants the newest Relay. `install` is true
    /// only when the person pressed its button.
    Update { install: bool },
    /// Relay's core has updates waiting.
    Wake,
    Quit,
}

pub(crate) enum HttpReply {
    /// A file of the built client, as a path inside its folder.
    File(String),
    /// `index.html`: the client routes by path.
    Page,
    Json(Response),
    Bytes(Bytes),
}

/// A binary answer, for media decrypted in Rust. It stays in memory: it is
/// wiped when dropped, and the host hands it to the page without a file.
/// The copy the WebView receives is outside our reach.
pub(crate) struct Bytes {
    pub(crate) status: u16,
    pub(crate) content_type: String,
    pub(crate) bytes: zeroize::Zeroizing<Vec<u8>>,
}

pub(crate) enum WsOut {
    Text(String),
    Close { code: u16, reason: String },
}

/// Where the bridge sends what is not an answer to a request.
pub(crate) struct Host {
    /// The page's origin, like `http://127.0.0.1:47800`.
    pub origin: String,
    /// The gateway address the page is told to use.
    pub gateway: String,
    /// Runs `window.__relayHost.deliver(<json>)` in the page.
    pub deliver: Box<dyn Fn(String) + Send>,
    /// The page's token from the last run, so the page stays signed in over
    /// a restart. `None` makes a new one.
    pub token: Option<String>,
    /// Closes the window. The bridge has stopped by the time it is closed.
    pub close: Box<dyn Fn() + Send>,
    /// Brings the window to the front, also from the notification area.
    pub show: Box<dyn Fn() + Send>,
}

pub(crate) struct Core {
    engine: Engine,
    network: Network,
    repaint: egui::Context,
    host: Host,
    data_dir: std::path::PathBuf,
    /// The page's token for this run. It never leaves this PC and names no
    /// Relay session: the sessions stay in Relay's core.
    token: String,
    /// The server URL behind each signed-in server id.
    urls: HashMap<String, String>,
    /// Relay's core holds one live server connection. This is its server id.
    active: Option<String>,
    /// A switch to another server that is under way, with the commands that
    /// wait for it and when they were queued.
    switching: Option<(String, Vec<Command>, u64)>,
    /// The server that connected last, to return to when a switch fails.
    home: Option<String>,
    quitting: bool,
    /// Invitation links nobody has taken yet. The link is a capability, so
    /// it is never printed.
    invitations: Vec<String>,
    /// Reconnects every saved login, and knows which are away.
    keeper: keeper::Keeper,
    /// The server to put in use first at start.
    preferred: Option<String>,
    /// A page that identified before any server answered, since when.
    greeting: Option<(Conn, u64)>,
    /// READY went out without a connected server; the first one to connect
    /// makes the page identify again and get the full state.
    offline_ready: bool,
    /// Not before this time: putting another server in use after a failure.
    activate_at: u64,
    /// The server on this PC starts once the one that was open last is in use,
    /// or at this time. Relay's core does nothing else while it starts.
    own_waits_until: Option<u64>,
    sinks: HashMap<Conn, Box<dyn Fn(WsOut) + Send>>,
    waiting: HashMap<Ticket, Box<dyn FnOnce(HttpReply) + Send>>,
    next_request: u64,
    unknown: HashSet<String>,
    /// When the connection worker was last replaced, so one that keeps
    /// failing is not started again and again.
    revived: Vec<std::time::Instant>,
}

/// How long the server on this PC lets another one go first at a start.
const OWN_SERVER_PAUSE_MS: u64 = 2_500;

/// How often the connection worker may be replaced, and within how long.
const REVIVE_LIMIT: (usize, Duration) = (3, Duration::from_secs(600));

impl Core {
    /// One message of the window.
    fn event(&mut self, event: HostEvent) {
        match event {
            HostEvent::Http {
                method,
                path_and_query,
                body,
                reply,
            } => self.http(&method, &path_and_query, &body, reply),
            HostEvent::WsOpen { conn, sink } => {
                if self.engine.open(conn).is_ok() {
                    self.sinks.insert(conn, sink);
                }
            }
            HostEvent::WsText { conn, text } => {
                let online = self.online();
                let asked = self.engine.text(conn, &text, now_ms(), &online);
                self.gateway(asked);
            }
            HostEvent::WsBinary { conn, bytes } => {
                let online = self.online();
                let asked = self.engine.binary(conn, &bytes, now_ms(), &online);
                self.gateway(asked);
            }
            HostEvent::WsClosed { conn } => {
                self.engine.closed(conn);
                self.sinks.remove(&conn);
            }
            HostEvent::WsReset => {
                let conns: Vec<Conn> = self.engine.connections().collect();
                for conn in conns {
                    self.engine.closed(conn);
                    self.sinks.remove(&conn);
                }
            }
            HostEvent::Invoke { json } => self.invoke(&json),
            HostEvent::Invitation { link } => {
                self.open_invitation(link);
            }
            HostEvent::Update { install } => relay_only::updates::from_recovery(self, install),
            HostEvent::Wake | HostEvent::Quit => {}
        }
    }

    /// Everything the bridge does on every turn of its loop. Each part is
    /// guarded by itself: a fault in one must not take the others, the page's
    /// answers or the connection down with it.
    fn pass(&mut self, pace: &mut Pace) {
        while let Ok(update) = self.network.try_update() {
            guarded("an update of the connection", || self.update(update));
        }
        for (area, resting) in AREAS.iter().zip(&mut pace.resting) {
            if resting.is_some_and(|until| std::time::Instant::now() < until) {
                continue;
            }
            let at = std::time::Instant::now();
            struct End(&'static str, std::time::Instant); impl Drop for End { fn drop(&mut self) { if self.1.elapsed().as_millis() > 20 { crate::client_log::trace(&format!("slow tick {} {} ms", self.0, self.1.elapsed().as_millis())); } } }
            let _end = End(area.name, at);
            *resting = (!guarded(area.name, || (area.tick)(self)))
                .then(|| std::time::Instant::now() + Duration::from_secs(5));
        }
        guarded("the bridge", || self.upkeep(pace));
    }

    fn upkeep(&mut self, pace: &mut Pace) {
        if pace.unread_at.is_none_or(|at| at.elapsed() >= Duration::from_millis(500)) {
            pace.unread_at = Some(std::time::Instant::now());
            let count = total_unread(self);
            if pace.unread != Some(count) {
                crate::web_shell::set_unread(count);
                pace.unread = Some(count);
            }
        }
        self.keep_connected();
        self.engine.expire(now_ms());
        // A switch that never connected: its commands' tickets have expired.
        if matches!(&self.switching, Some((_, _, since)) if now_ms().saturating_sub(*since) > 30_000)
        {
            self.switching = None;
            // `keep_connected` goes back to the server that worked.
            log_line!("bridge", "the other server did not answer");
        }
        self.carry_out();
        if !self.quitting && now_ms().saturating_sub(pace.last_save) > 5_000 {
            pace.last_save = now_ms();
            messaging::save_last_opened();
            if let Err(error) = self.engine.ids().save() {
                log_line!("bridge", "cannot save the id map: {error}");
            }
        }
    }

    /// Brings the connection back after an update that was cancelled, or when
    /// its worker thread ended by itself. Without this, every later click is
    /// answered with "Connection is busy" until Relay is restarted.
    fn revive(&mut self) {
        let lost = self.network.worker_lost();
        if !lost && !self.network.closing() {
            return;
        }
        if self.revived.len() >= REVIVE_LIMIT.0 {
            self.revived.retain(|at| at.elapsed() < REVIVE_LIMIT.1);
            if self.revived.len() >= REVIVE_LIMIT.0 {
                return;
            }
        }
        let ctx = self.repaint.clone();
        if lost {
            log_line!("bridge", "the connection worker ended by itself, starting a new one");
            self.network.replace_lost_worker(&ctx);
        } else {
            self.network.reopen_if_stopped(&ctx);
        }
        // An unusually slow command may still hold the old worker.
        if self.network.closing() {
            return;
        }
        self.revived.push(std::time::Instant::now());
        if let Some((_, _, since)) = self.switching.take() {
            self.engine.fail_since(
                since.saturating_sub(50),
                now_ms(),
                &Response::error(
                    503,
                    "RELAY_SERVER_AWAY",
                    "Relay's connection was started again. Try again.",
                ),
            );
        }
        self.active = None;
        self.keeper.restart(now_ms());
        prepare_startup(self);
        // The other servers first: starting the one on this PC takes seconds.
        self.keep_connected();
        restore_own_server(self);
        self.update(Update::VoiceLeft);
    }

    /// Send a command to Relay's core.
    pub(crate) fn network(&self) -> &Network {
        &self.network
    }

    /// Send a command and report a refusal as a 503 answer.
    pub(crate) fn send(&self, command: Command) -> Result<(), Response> {
        self.network
            .send(command)
            .map_err(|error| Response::error(503, "RELAY_BUSY", &error))
    }

    /// The server Relay's core is connected to right now. Commands only run
    /// there: the core refuses a command for another server.
    pub(crate) fn active_server(&self) -> Option<&str> {
        self.active.as_deref()
    }

    /// Send a command that must run on `server_id`. When another server is
    /// active, the core is switched first and the command goes out once that
    /// server reports `Connected`. Pair it with a ticket: if the switch does
    /// not finish, the ticket's 30 s limit answers the page.
    pub(crate) fn on_server(&mut self, server_id: &str, command: Command) -> Result<(), Response> {
        if self.active.as_deref() == Some(server_id) && self.switching.is_none() {
            return self.send(command);
        }
        if let Some((target, queued, _)) = &mut self.switching {
            if target == server_id {
                queued.push(command);
                return Ok(());
            }
            return Err(Response::error(
                503,
                "RELAY_BUSY",
                "Relay is switching to another server. Try again.",
            ));
        }
        let Some(url) = self.urls.get(server_id).cloned() else {
            return Err(Response::error(
                404,
                "UNKNOWN_SERVER",
                "Relay is not signed in there.",
            ));
        };
        self.switch_to(server_id, url)?;
        self.switching = Some((server_id.to_owned(), vec![command], now_ms()));
        self.keeper.hurry(server_id, now_ms());
        Ok(())
    }

    /// The switch to `url` failed: say so to whoever waits for that server
    /// now, instead of when their time runs out, and free the others.
    fn switch_failed(&mut self, url: &str, error: &str) {
        let Some((target, _, since)) = self.switching.take_if(|(target, _, _)| {
            self.urls.get(target).is_some_and(|known| known == url)
        }) else {
            return;
        };
        log_line!("bridge", "could not open a joined server: {error}");
        self.engine.fail_since(
            since.saturating_sub(50),
            now_ms(),
            &Response::error(503, "RELAY_SERVER_AWAY", error),
        );
        self.activate_at = now_ms() + 3_000;
        self.keeper.hurry(&target, now_ms() + 1_000);
    }

    /// Keep a saved login connected from now on.
    pub(crate) fn keep(&mut self, url: &str, server_id: &str) {
        let url = crate::community::normalize_url(url).unwrap_or_else(|_| url.to_owned());
        self.keeper.keep(&url, server_id, now_ms());
        self.urls.insert(server_id.to_owned(), url);
    }

    /// The person signed out of this server or removed it.
    pub(crate) fn unkeep(&mut self, url: &str) {
        self.keeper.drop(url);
    }

    fn keeper(&self) -> &keeper::Keeper {
        &self.keeper
    }

    /// Reopens saved logins that are due and puts one in use when none is.
    fn keep_connected(&mut self) {
        let now = now_ms();
        for (url, server_id) in self.keeper.due(now) {
            let sent = self.network.send(Command::Reopen {
                url: url.clone(),
                expected_server_id: Some(server_id).filter(|id| !id.is_empty()),
            });
            if sent.is_err() {
                break;
            }
            self.keeper.trying(&url);
        }
        if self.active.is_none()
            && self.switching.is_none()
            && now >= self.activate_at
            && (self.greeting.is_some()
                || self.own_waits_until.is_some()
                || self.engine.connections().next().is_some())
        {
            // The server that was open last gets its first answer first.
            let preferred_pending = self
                .preferred
                .as_ref()
                .and_then(|id| self.urls.get(id))
                .is_some_and(|url| self.keeper.is_new(url));
            let call = voice::call_server();
            let next = self.keeper.next_active(
                call.as_deref(),
                &[self.home.as_deref(), self.preferred.as_deref()],
            );
            if let Some(server_id) = next.filter(|_| !preferred_pending) {
                self.activate_at = now + 3_000;
                self.load(&server_id);
            } else if !preferred_pending {
                let moved = self.keeper.next_moved().filter(|(_, id)| {
                    call.as_ref().is_none_or(|call| call == id)
                });
                if let Some((_, server_id)) = moved {
                    self.activate_at = now + 60_000;
                    self.load(&server_id);
                }
            }
        }
        if let Some(limit) = self.own_waits_until {
            let settled = self.active.is_some()
                || self.switching.is_none() && !self.keeper.others_pending();
            if settled || now >= limit {
                self.own_waits_until = None;
                restore_own_server(self);
            }
        }
        self.greet();
        if self.keeper.news(now) {
            relay_only::connections_changed(self);
        }
    }

    /// Answers a page that is waiting for its READY.
    fn greet(&mut self) {
        let Some((conn, since)) = self.greeting else {
            return;
        };
        let servers = self.engine.servers().len();
        match self.keeper.greeting(
            servers,
            self.active.is_some(),
            now_ms().saturating_sub(since),
        ) {
            keeper::Greeting::Wait => {}
            keeper::Greeting::SignIn => {
                self.greeting = None;
                // Nobody is signed in to a Relay server: the page must sign
                // in again.
                self.engine.reject(conn);
            }
            keeper::Greeting::Ready => {
                self.greeting = None;
                self.send_ready(conn);
            }
        }
    }

    /// Connect the core to a joined server. `Resume` reuses the session held
    /// in memory or the saved sign-in, and refuses a server whose identity
    /// has changed.
    fn switch_to(&self, server_id: &str, url: String) -> Result<(), Response> {
        self.send(Command::Resume {
            url,
            expected_server_id: Some(server_id.to_owned()),
        })
    }

    /// The page selected a joined server that has no connection yet in this
    /// run: connect, and its `GUILD_CREATE` fills the placeholder.
    fn load(&mut self, server_id: &str) {
        if self.switching.is_some() || self.active.as_deref() == Some(server_id) {
            return;
        }
        let Some(url) = self.urls.get(server_id).cloned() else {
            return;
        };
        match self.switch_to(server_id, url) {
            Ok(()) => self.switching = Some((server_id.to_owned(), Vec::new(), now_ms())),
            Err(_) => log_line!("bridge", "could not connect to a joined server"),
        }
    }

    /// Invitation links that arrived from outside (a `relay://` link opened
    /// in Windows, or the one Relay was started with), oldest first. The
    /// area that owns the join screen takes them in its `tick` hook; they
    /// wait here until it does, so none is lost before the page is ready.
    /// Opens Relay's join screen for an invitation link.
    pub(crate) fn open_invitation(&mut self, link: String) {
        // A few are plenty; more than that is not a person clicking.
        if self.invitations.len() < 8 {
            self.invitations.push(link);
        }
    }

    pub(crate) fn take_invitations(&mut self) -> Vec<String> {
        std::mem::take(&mut self.invitations)
    }

    /// The signed-in Relay servers with their last snapshot.
    pub(crate) fn servers(&self) -> &[Bootstrap] {
        self.engine.servers()
    }

    pub(crate) fn server(&self, server_id: &str) -> Option<&Bootstrap> {
        self.engine.server(server_id)
    }

    /// The URL of a signed-in server, as `CommandOrigin` wants it.
    pub(crate) fn server_url(&self, server_id: &str) -> Option<&str> {
        self.urls.get(server_id).map(String::as_str)
    }

    pub(crate) fn ids(&mut self) -> &mut IdMap {
        self.engine.ids()
    }

    pub(crate) fn engine(&mut self) -> &mut Engine {
        &mut self.engine
    }

    /// Relay's settings folder (holds `preferences.json` and the id map).
    pub(crate) fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// The page's origin. Media URLs must be absolute on it.
    pub(crate) fn origin(&self) -> &str {
        &self.host.origin
    }

    pub(crate) fn now_ms(&self) -> u64 {
        now_ms()
    }

    /// A request id for a `Command` that no other area uses.
    pub(crate) fn request_id(&mut self) -> u64 {
        self.next_request += 1;
        self.next_request
    }

    pub(crate) fn defer(&mut self) -> Ticket {
        self.engine.defer(now_ms())
    }

    /// Brings Relay's window to the front, for example when a notification
    /// was clicked. Works when the window sits in the notification area.
    #[allow(dead_code)]
    pub(crate) fn show_window(&self) {
        (self.host.show)();
    }

    /// Ends Relay: the bridge finishes this turn of its loop, saves the id
    /// map and stops, and the window closes. For the update handoff.
    #[allow(dead_code)]
    pub(crate) fn quit(&mut self) {
        self.quitting = true;
    }

    pub(crate) fn complete(&mut self, ticket: Ticket, response: Response) {
        self.engine.complete(ticket, response);
    }

    /// Like `complete`, with a binary answer. Does nothing when the ticket has
    /// already been answered or has timed out.
    #[allow(dead_code)]
    pub(crate) fn complete_bytes(&mut self, ticket: Ticket, bytes: Bytes) {
        if let Some(reply) = self.waiting.remove(&ticket) {
            reply(HttpReply::Bytes(bytes));
        }
    }

    /// A gateway event for every open connection of the page.
    pub(crate) fn dispatch(&mut self, dispatch: Dispatch) {
        self.engine.dispatch(&dispatch);
    }

    /// A `relay.invoke` result or event for the page.
    pub(crate) fn deliver(&self, message: &Value) {
        (self.host.deliver)(message.to_string());
    }

    /// The headless context whose repaint requests wake the bridge. Pass it
    /// where Relay's core or the voice engine wants an `egui::Context`.
    pub(crate) fn repaint_context(&self) -> &egui::Context {
        &self.repaint
    }

    /// Open an http(s) address in the person's browser. The repaint context
    /// is headless: nothing reads its output, so its `open_url` opens nothing
    /// (Relay account sign-ins waited for a browser that never came).
    pub(crate) fn open_in_browser(&self, url: &str) {
        if let Err(error) = open_in_browser(url) {
            log_line!("bridge", "{error}");
        }
    }

    /// The token the page must present. Only the sign-in route hands it out.
    pub(crate) fn page_token(&self) -> &str {
        &self.token
    }

    // The host's side

    fn http(
        &mut self,
        method: &str,
        path_and_query: &str,
        body: &[u8],
        reply: Box<dyn FnOnce(HttpReply) + Send>,
    ) {
        let outcome = match rest::classify(method, path_and_query, body) {
            Target::Discovery => {
                let mut features = discovery::Features::stage_one();
                for area in AREAS {
                    (area.features)(&mut features);
                }
                Outcome::Now(Response::ok(discovery::document(
                    &self.host.origin,
                    &self.host.gateway,
                    &features,
                )))
            }
            Target::Asset(path) => return reply(HttpReply::File(path)),
            Target::Page => return reply(HttpReply::Page),
            Target::Api(request) => self.route(&request, |area| area.rest),
            Target::Media(request) => self.route(&request, |area| area.media),
        };
        match outcome {
            Outcome::Now(response) => reply(HttpReply::Json(response)),
            Outcome::Bytes(bytes) => reply(HttpReply::Bytes(bytes)),
            Outcome::Later(ticket) => {
                self.waiting.insert(ticket, reply);
            }
        }
    }

    fn route(
        &mut self,
        request: &Request,
        hook: fn(&Area) -> fn(&mut Core, &Request) -> Option<Outcome>,
    ) -> Outcome {
        for area in AREAS {
            if let Some(outcome) = hook(area)(self, request) {
                return outcome;
            }
        }
        let shape = rest::route_shape(request);
        if self.unknown.insert(shape.clone()) {
            log_line!("bridge", "no route for {}", shape.replacen('/', " /", 1));
        }
        Outcome::Now(rest::unknown_route(request))
    }

    fn online(&self) -> impl Fn(&str, &str) -> bool {
        let online: HashSet<(String, String)> = self
            .engine
            .servers()
            .iter()
            .flat_map(|server| {
                let own = (server.server_id.clone(), server.user.id.clone());
                server
                    .presence
                    .iter()
                    .filter(|presence| !matches!(presence.status.as_str(), "offline" | "invisible"))
                    .map(|presence| (server.server_id.clone(), presence.user_id.clone()))
                    .chain(std::iter::once(own))
                    .collect::<Vec<_>>()
            })
            .collect();
        move |server: &str, user: &str| online.contains(&(server.to_owned(), user.to_owned()))
    }

    fn gateway(&mut self, asked: Vec<Asked>) {
        for ask in asked {
            match ask {
                Asked::Identify { conn, token } => self.identify(conn, &token),
                Asked::GuildSync {
                    conn,
                    server_id,
                    mut guild,
                } => {
                    for area in AREAS {
                        (area.guild)(self, &server_id, &mut guild);
                    }
                    self.engine.dispatch_to(
                        conn,
                        &Dispatch {
                            event: "GUILD_SYNC",
                            data: guild,
                        },
                    );
                }
                Asked::Load { server_id } => self.load(&server_id),
                Asked::Op { op, data, .. } => {
                    let taken = AREAS.iter().any(|area| (area.op)(self, op, &data));
                    if !taken && self.unknown.insert(format!("op {op}")) {
                        log_line!("bridge", "no handler for gateway op {op}");
                    }
                }
            }
        }
    }

    fn identify(&mut self, conn: Conn, token: &str) {
        if token != self.token {
            return self.engine.reject(conn);
        }
        self.greeting = Some((conn, now_ms()));
        self.greet();
    }

    fn send_ready(&mut self, conn: Conn) {
        let now = now_ms();
        let session = format!("relay-{}", uuid::Uuid::new_v4().simple());
        let Some(mut ready) = self.engine.build_ready(&session, now) else {
            return self.engine.reject(conn);
        };
        self.offline_ready = self.engine.servers().is_empty();
        let server_ids: Vec<String> = self
            .engine
            .servers()
            .iter()
            .map(|server| server.server_id.clone())
            .collect();
        if let Some(guilds) = ready.get_mut("guilds").and_then(Value::as_array_mut) {
            for (server_id, guild) in server_ids.iter().zip(guilds.iter_mut()) {
                for area in AREAS {
                    (area.guild)(self, server_id, guild);
                }
            }
        }
        for area in AREAS {
            (area.ready)(self, &mut ready);
        }
        self.engine.ready(conn, ready);
    }

    /// A server connected or sent a new snapshot: tell the page.
    fn server_changed(&mut self, url: Option<&str>, bootstrap: Bootstrap) {
        let server_id = bootstrap.server_id.clone();
        if let Some(url) = url {
            self.urls.insert(server_id.clone(), url.to_owned());
        }
        let previous = self.engine.server(&server_id);
        let switched = previous.is_some_and(|old| old.user.id != bootstrap.user.id);
        let initial = previous.is_none() || switched;
        if switched {
            messaging::forget_history(self, &server_id);
        }
        self.engine.set_server(bootstrap);
        if std::mem::take(&mut self.offline_ready) {
            return self.engine.server_lost();
        }
        self.publish_snapshot(&server_id, initial);
    }

    /// This PC's servers share one address and only one of them runs. The one
    /// that was open there before cannot be reached now, so it leaves the page.
    fn drop_replaced(&mut self, url: &str, server_id: &str) {
        if !crate::local_host::is_local_url(url) {
            return;
        }
        let replaced: Vec<String> = self
            .urls
            .iter()
            .filter(|(id, known)| known.as_str() == url && id.as_str() != server_id)
            .map(|(id, _)| id.clone())
            .collect();
        for id in replaced {
            relay_only::drop_guild(self, &id);
            self.urls.remove(&id);
        }
    }

    fn publish_snapshot(&mut self, server_id: &str, initial: bool) {
        let now = now_ms();
        let Some(mut guild) = self.engine.guild(server_id, now) else { return };
        for area in AREAS {
            (area.guild)(self, server_id, &mut guild);
        }
        let online = self.online();
        self.engine.publish_snapshot(guild, initial, now, &online);
    }

    /// `server_id` is in use now: send what waited for it.
    fn finish_switch(&mut self, server_id: &str) {
        let Some((target, queued, since)) = self.switching.take() else {
            return;
        };
        if target != server_id {
            // Another sign-in finished first; the switch may still come.
            self.switching = Some((target, queued, since));
            return;
        }
        for command in queued {
            if let Err(error) = self.network.send(command) {
                log_line!("bridge", "a queued command was refused: {error}");
            }
        }
    }

    fn update(&mut self, update: Update) {
        match &update {
            Update::Connected { url, bootstrap, .. }
            | Update::AccountLoginComplete { url, bootstrap, .. } => {
                log_line!("bridge", "connected to a server");
                self.active = Some(bootstrap.server_id.clone());
                self.home = Some(bootstrap.server_id.clone());
                self.drop_replaced(url, &bootstrap.server_id);
                self.keeper.connected(url, &bootstrap.server_id);
                self.server_changed(Some(url), (**bootstrap).clone());
                self.finish_switch(&bootstrap.server_id);
            }
            Update::Bootstrap(bootstrap) => self.server_changed(None, bootstrap.clone()),
            Update::CommunityBootstrap { url, bootstrap } => {
                self.server_changed(Some(url), bootstrap.clone())
            }
            Update::Reopened { url, outcome } => {
                self.keeper.reopened(url, outcome, now_ms());
            }
            Update::Communities(open) => {
                let open: Vec<&str> = open.iter().map(|c| c.url.as_str()).collect();
                self.keeper.reconcile(
                    &open,
                    |url| crate::credential_vault::load(url).ok().flatten().is_some(),
                    now_ms(),
                );
            }
            Update::ConnectionState { url, status } => {
                self.keeper.status(url, status, now_ms());
            }
            Update::OpenFailed { url, error } => self.switch_failed(url, error),
            // The community's host moved: the same account and history at a
            // new address.
            Update::CommunityMoved {
                origin,
                url,
                bootstrap,
                ..
            } => {
                self.active = Some(bootstrap.server_id.clone());
                self.home = Some(bootstrap.server_id.clone());
                self.keeper.moved(&origin.url, url, &bootstrap.server_id);
                remember_move(&origin.url, url);
                self.server_changed(Some(url), (**bootstrap).clone());
                self.finish_switch(&bootstrap.server_id);
            }
            Update::Error(error) => log_line!("bridge", "{error}"),
            Update::LocalRestored { .. } => self.keeper.own_started(now_ms()),
            Update::LocalHostFailed(error) => {
                self.keeper.own_starts(false);
                log_line!("server", "{error}")
            }
            Update::RequestFailed { request_id, error } => {
                log_line!("bridge", "request {request_id} failed: {error}")
            }
            // The page reconnects and waits; READY is refused until a server
            // is back.
            Update::Disconnected => {
                self.active = None;
                // During a switch the page keeps its connection: the other
                // servers' guilds stay as they were.
                if self.switching.is_none() {
                    log_line!("bridge", "Relay lost its server connection");
                    self.engine.server_lost()
                }
            }
            _ => {}
        }
        for area in AREAS {
            (area.on_update)(self, &update);
        }
    }

    fn invoke(&mut self, json: &str) {
        let Ok(message) = serde_json::from_str::<Value>(json) else {
            return;
        };
        if message.get("op").and_then(Value::as_str) != Some("relay.invoke") {
            return;
        }
        let (Some(id), Some(method)) = (
            message.get("id").and_then(Value::as_u64),
            message.get("method").and_then(Value::as_str),
        ) else {
            return;
        };
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        if !AREAS
            .iter()
            .any(|area| (area.invoke)(self, id, method, &params))
        {
            self.deliver(&serde_json::json!({
                "kind": "result", "id": id, "ok": false,
                "error": {"code": "unknown_method", "message": format!("Relay has no method {method}")}
            }));
        }
    }

    fn carry_out(&mut self) {
        for effect in self.engine.take_effects() {
            match effect {
                Effect::Frame { conn, text } => {
                    if let Some(sink) = self.sinks.get(&conn) {
                        sink(WsOut::Text(text));
                    }
                }
                Effect::Close { conn, code, reason } => {
                    log_line!("bridge", "closing gateway connection {conn}: {code} {reason}");
                    if let Some(sink) = self.sinks.remove(&conn) {
                        sink(WsOut::Close { code, reason });
                    }
                }
                Effect::Answer { ticket, response } => {
                    if let Some(reply) = self.waiting.remove(&ticket) {
                        reply(HttpReply::Json(response));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
impl Core {
    /// A bridge with one signed-in server and a page that got READY. It opens
    /// no window and connects nowhere.
    pub(crate) fn for_test(data_dir: &Path, bootstrap: Bootstrap) -> Self {
        let repaint = egui::Context::default();
        let server_id = bootstrap.server_id.clone();
        let mut core = Core {
            engine: Engine::new(IdMap::open(data_dir).unwrap()),
            network: Network::with_call_alerts(repaint.clone(), None),
            repaint,
            host: Host {
                origin: "http://127.0.0.1:1".into(),
                gateway: String::new(),
                deliver: Box::new(|_| {}),
                token: None,
                close: Box::new(|| {}),
                show: Box::new(|| {}),
            },
            data_dir: data_dir.to_path_buf(),
            token: "page".into(),
            urls: HashMap::from([(server_id.clone(), "https://server.example".into())]),
            active: Some(server_id),
            switching: None,
            home: None,
            quitting: false,
            invitations: Vec::new(),
            keeper: keeper::Keeper::default(),
            preferred: None,
            greeting: None,
            offline_ready: false,
            activate_at: 0,
            own_waits_until: None,
            sinks: HashMap::new(),
            waiting: HashMap::new(),
            next_request: 1 << 40,
            unknown: HashSet::new(),
            revived: Vec::new(),
        };
        core.engine.set_server(bootstrap);
        core.engine.open(1).unwrap();
        core.engine
            .text(1, r#"{"op":2,"d":{"token":"page","flags":30}}"#, now_ms(), &|_, _| true);
        let ready = core.engine.build_ready("s", now_ms()).unwrap();
        core.engine.ready(1, ready);
        core.engine.take_effects();
        core
    }

    /// A second server the test is signed in to, at `https://<id>.example`.
    pub(crate) fn connect_for_test(&mut self, bootstrap: Bootstrap) {
        let id = bootstrap.server_id.clone();
        self.urls.insert(id.clone(), format!("https://{id}.example"));
        self.engine.set_server(bootstrap);
    }

    /// The events the page got since the last call: name and content.
    pub(crate) fn events_for_test(&mut self) -> Vec<(String, Value)> {
        self.engine
            .take_effects()
            .into_iter()
            .filter_map(|effect| match effect {
                Effect::Frame { text, .. } => {
                    let mut frame: Value = serde_json::from_str(&text).unwrap();
                    let name = frame["t"].as_str()?.to_owned();
                    Some((name, frame["d"].take()))
                }
                _ => None,
            })
            .collect()
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

/// What to do when the bridge starts, before the page asks for anything.
pub(crate) enum Start {
    /// Open the saved session of this server, like the egui app does.
    Resume {
        url: String,
        expected_server_id: Option<String>,
    },
    /// Sign in with a password (smoke runs; never saved).
    Password {
        url: String,
        username: String,
        password: String,
    },
    Nothing,
}

/// The servers the person has joined, from `preferences.json`: id, address
/// and name. Entries without an id (never connected) are left out.
fn saved_servers() -> Vec<(String, String, String)> {
    // media::open already loaded and decrypted these preferences.
    let entries: Vec<Value> = media::prefs_get("communities").unwrap_or_default();
    let text = |entry: &Value, key: &str| {
        entry
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    entries.iter()
        .filter_map(|entry| {
            let (server_id, url) = (text(entry, "server_id"), text(entry, "url"));
            if server_id.is_empty() || url.is_empty() {
                return None;
            }
            let name = Some(text(entry, "name"))
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| url.clone());
            Some((server_id, url, name))
        })
        .collect()
}

/// The saved list and the start server follow a community that moved.
fn remember_move(old: &str, url: &str) {
    let mut saved: Vec<crate::community::SavedCommunity> =
        media::prefs_get("communities").unwrap_or_default();
    for entry in saved.iter_mut().filter(|entry| entry.url == old) {
        entry.url = url.to_owned();
    }
    let mut result = media::prefs_set("communities", &saved);
    if media::prefs_get::<String>("server").as_deref() == Some(old) {
        result = result.and_then(|_| media::prefs_set("server", &url));
    }
    if let Err(error) = result {
        log_line!("bridge", "could not save a community's new address: {error}");
    }
}

/// Which hosted local server (if any) belongs to this PC and should start
/// again before saved logins reopen. Joining someone else's server never
/// creates an `AppHost` record or matches `managed-instance.json`, so this
/// returns `None` there.
fn local_restore_expected(
    data: &Path,
    communities: &[crate::community::SavedCommunity],
) -> Option<String> {
    crate::local_host::AppHost::load(data)
        .map(|p| p.server_id)
        .or_else(|| {
            let managed =
                crate::local_host::read_record(&data.join("managed-instance.json")).ok()?;
            communities
                .iter()
                .find(|c| managed["server_id"].as_str() == Some(c.server_id.as_str()))
                .map(|c| c.server_id.clone())
        })
        .filter(|id| uuid::Uuid::parse_str(id).is_ok())
}

/// Replay saved transport settings (iroh routes, accepted plain-http
/// addresses, remember-session choice) before any saved session resumes.
fn prepare_startup(core: &Core) {
    crate::service_route::set_mode(media::prefs_get::<crate::route_choice::ConnectionPrefs>("connection").unwrap_or_default().mode);
    let communities: Vec<crate::community::SavedCommunity> =
        media::prefs_get("communities").unwrap_or_default();
    for community in &communities {
        if let Some(iroh) = &community.iroh {
            crate::iroh_route::register(iroh);
        }
    }
    let unencrypted_ok: Vec<String> = media::prefs_get("unencrypted_ok").unwrap_or_default();
    for url in unencrypted_ok {
        let _ = core.network.send(Command::AllowUnencrypted { url });
    }
    let remember = media::prefs_get::<bool>("remember_session").unwrap_or(true);
    let _ = core
        .network
        .send(Command::RememberNextLogins { enabled: remember });
}

/// Starts the server this PC hosts again, if it hosts one.
fn restore_own_server(core: &mut Core) {
    let communities: Vec<crate::community::SavedCommunity> =
        media::prefs_get("communities").unwrap_or_default();
    match crate::handover_runtime::remembered() {
        Ok(Some(_)) => {
            if let Err(error) = core.network.send(Command::RestoreHandoverHost) {
                log_line!("bridge", "could not restart the transferred host: {error}");
            }
        }
        Err(fault) => {
            log_line!("bridge", "the saved transferred host could not start: {}",
                fault.message()
            );
        }
        Ok(None) => {
            if let (Some(server), Ok(data)) = (
                crate::local_host::server_binary(),
                crate::local_host::data_directory(),
            ) {
                if let Some(expected) = local_restore_expected(&data, &communities) {
                    if let Err(error) = core.network.send(Command::RestoreLocal {
                        server,
                        data,
                        expected,
                    }) {
                        log_line!("bridge", "could not restart this PC's server: {error}");
                    } else {
                        core.keeper.own_starts(true);
                    }
                }
            }
        }
    }
}

fn total_unread(core: &Core) -> u64 {
    if !media::prefs_get::<bool>("taskbar_badge").unwrap_or(true) {
        return 0;
    }
    core.servers()
        .iter()
        .flat_map(|bootstrap| &bootstrap.read_states)
        .map(|read| read.unread_count)
        .fold(0u64, u64::saturating_add)
}

/// What the bridge's loop keeps between its turns.
struct Pace {
    last_save: u64,
    unread_at: Option<std::time::Instant>,
    unread: Option<u64>,
    /// When an area whose turn failed may have the next one.
    resting: Vec<Option<std::time::Instant>>,
}

/// Runs one piece of the bridge's work. A fault in it is noted (the panic hook
/// writes where) and ends only this piece: before, it ended the bridge, and
/// the window stayed open without answering a single click. Work that held
/// the bridge for long is noted too, since every click waits for it.
fn guarded(what: &str, work: impl FnOnce()) -> bool {
    let started = std::time::Instant::now();
    let whole = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).is_ok();
    if !whole {
        log_line!("bridge", "{what} failed; Relay goes on without it");
    }
    let held = started.elapsed();
    if held >= Duration::from_secs(3) {
        log_line!("bridge", "{what} held Relay for {} s", held.as_secs());
    }
    whole
}

/// The id map can be held for a moment by a virus scanner or a backup.
fn open_ids(data_dir: &Path) -> Result<IdMap, String> {
    let mut tries = 0;
    loop {
        match IdMap::open(data_dir) {
            Ok(ids) => return Ok(ids),
            Err(error) if tries >= 10 => return Err(format!("cannot open the id map: {error}")),
            Err(_) => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

/// Runs the bridge until `HostEvent::Quit` or until every sender is gone.
/// `data_dir` holds the id map. `wake` must send `HostEvent::Wake` into
/// `events`.
pub(crate) fn run(
    events: mpsc::Receiver<HostEvent>,
    wake: impl Fn() + Send + Sync + 'static,
    host: Host,
    data_dir: &Path,
    start: Start,
) -> Result<(), String> {
    crate::client_log::trace("bridge");
    let ids = open_ids(data_dir)?;
    crate::client_log::trace("ids");
    media::open(data_dir);
    crate::client_log::trace("media open");
    let repaint = egui::Context::default();
    let wake = std::sync::Arc::new(wake);
    let direct_wake = DirectWake::attach(&repaint, wake.clone());
    wake_on_repaint(&repaint, wake);
    let mut host = host;
    let host_token = host
        .token
        .take()
        .unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string());
    let mut core = Core {
        engine: Engine::new(ids),
        network: Network::with_call_alerts(repaint.clone(), None),
        repaint,
        host,
        data_dir: data_dir.to_path_buf(),
        token: host_token,
        urls: HashMap::new(),
        active: None,
        switching: None,
        home: None,
        quitting: false,
        invitations: Vec::new(),
        keeper: keeper::Keeper::default(),
        preferred: None,
        greeting: None,
        offline_ready: false,
        activate_at: 0,
        own_waits_until: None,
        sinks: HashMap::new(),
        waiting: HashMap::new(),
        next_request: 1 << 40,
        unknown: HashSet::new(),
        revived: Vec::new(),
    };
    crate::client_log::trace("core");
    let mut saved = Vec::new();
    let smoke_run = matches!(start, Start::Password { .. });
    let preferred_url = match &start {
        Start::Resume { url, .. } => Some(url.clone()),
        _ => None,
    };
    let mut own = None;
    for (server_id, url, name) in saved_servers() {
        // Every saved login is reopened, not only the last one: messages and
        // calls arrive from all of them.
        let login = (!smoke_run)
            .then(|| crate::credential_vault::load(&url).ok().flatten())
            .flatten();
        // The servers of this PC share one address. Only the one signed in to
        // there runs; the others wait in the list of hosted servers.
        let other = login.as_ref().and_then(|login| login.server_id.as_deref());
        if crate::local_host::is_local_url(&url) && other.is_some_and(|id| id != server_id) {
            continue;
        }
        if let Some(login) = login {
            let preferred = preferred_url.as_deref() == Some(url.as_str());
            if preferred {
                core.preferred = Some(server_id.clone());
            }
            if preferred || own.is_none() {
                own = Some((server_id.clone(), login.session.user.clone()));
            }
            core.keep(&url, &server_id);
        }
        core.urls.entry(server_id.clone()).or_insert(url);
        saved.push(Saved { server_id, name });
    }
    // Friends has its own saved login too, and is no community in that list.
    if let Some((url, server_id, user)) = (!smoke_run).then(relay_only::saved_friends_login).flatten() {
        if own.is_none() {
            own = Some((server_id.clone(), user));
        }
        core.keep(&url, &server_id);
    }
    core.engine.set_saved(saved);
    core.engine.set_own(own, core.preferred.clone());
    crate::client_log::trace("saved");
    prepare_startup(&core);
    // The server on this PC takes some seconds to start and the core does one
    // thing at a time, so another server is opened first. A login on this
    // PC's own server needs it running.
    let own_first = matches!(&start, Start::Resume { url, .. } if crate::local_host::is_local_url(url));
    if own_first {
        restore_own_server(&mut core);
    }
    let started = match start {
        // An address saved before server ids were kept is not in the list
        // above.
        Start::Resume {
            url,
            expected_server_id: None,
        } => core.network.send(Command::Resume {
            url,
            expected_server_id: None,
        }),
        Start::Resume { .. } => Ok(()),
        Start::Password {
            url,
            username,
            password,
        } => {
            let request_id = core.request_id();
            core.network.send(Command::Auth {
                authority: None,
                url,
                expected_server_id: None,
                request: relay_protocol::AuthRequest {
                    second_factor: None,
                    initial_protection: None,
                    username,
                    password,
                    invite: String::new(),
                },
                register: false,
                request_id,
            })
        }
        Start::Nothing => Ok(()),
    };
    if let Err(error) = started {
        log_line!("bridge", "could not start the saved session: {error}");
    }
    if !own_first && !smoke_run {
        core.own_waits_until = Some(now_ms() + OWN_SERVER_PAUSE_MS);
        core.keep_connected();
    }
    crate::client_log::trace("loop");
    let mut turn = 0;
    let mut pace = Pace {
        last_save: now_ms(),
        unread_at: None,
        unread: None,
        resting: vec![None; AREAS.len()],
    };
    loop {
        // Not everything wakes the loop, so it also looks by itself.
        let event = match events.recv_timeout(Duration::from_millis(100)) {
            Ok(event) => Some(event),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        match event {
            Some(HostEvent::Quit) => break,
            Some(HostEvent::Wake) => direct_wake.consumed(),
            Some(event) => {
                guarded("a request of the page", || core.event(event));
            }
            None => {}
        }
        core.pass(&mut pace);
        turn += 1; if turn < 12 { crate::client_log::trace("pass"); }
        if core.quitting {
            break;
        }
    }
    let _ = core.engine.ids().save();
    messaging::save_last_opened();
    voice::shutdown();
    relay_only::shutdown();
    crate::embedded_network::shutdown();
    if core.quitting {
        (core.host.close)();
    }
    Ok(())
}

/// Hand an http(s) address to Windows, which opens the default browser.
fn open_in_browser(url: &str) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Only web addresses open in the browser.".into());
    }
    #[cfg(windows)]
    {
        // Starting a browser can take Windows a while; the bridge answers the
        // page meanwhile instead of freezing every click until it is done.
        let url = url.to_owned();
        std::thread::Builder::new()
            .name("relay-open-browser".into())
            .spawn(move || {
                use windows::core::PCWSTR;
                use windows::Win32::System::Com::{
                    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED,
                    COINIT_DISABLE_OLE1DDE,
                };
                use windows::Win32::UI::{
                    Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL,
                };
                let wide: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
                let verb: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
                // Microsoft asks for COM on the thread that calls ShellExecute.
                let com = unsafe {
                    CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
                };
                let result = unsafe {
                    ShellExecuteW(
                        None,
                        PCWSTR(verb.as_ptr()),
                        PCWSTR(wide.as_ptr()),
                        PCWSTR::null(),
                        PCWSTR::null(),
                        SW_SHOWNORMAL,
                    )
                };
                if com.is_ok() {
                    unsafe { CoUninitialize() };
                }
                if result.0 as isize <= 32 {
                    log_line!("bridge", "Windows could not open your browser.");
                }
            })
            .map(|_| ())
            .map_err(|_| "Windows could not open your browser.".into())
    }
    #[cfg(not(windows))]
    {
        // Development runs only: no browser is started here. A test reads the
        // address from this file, since the log leaves addresses out.
        log_line!("bridge", "open in a browser: {url}");
        if let Some(file) = std::env::var_os("RELAY_DEV_BROWSER") {
            use std::io::Write;
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(file)
                .and_then(|mut file| writeln!(file, "{url}"))
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fault_in_one_part_of_the_bridge_leaves_the_rest_running() {
        assert!(guarded("a good part", || {}));
        assert!(!guarded("a bad part", || panic!("on purpose")));
    }

    #[test]
    fn local_restore_only_runs_for_a_server_owned_by_this_pc() {
        let dir = std::env::temp_dir().join(format!("relay-restore-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let own_id = "6f1c2b9e-4d4f-4c4e-9a59-2f1d6c1d0a11";
        let other_id = "11111111-2222-4333-8444-555555555555";
        let remote = vec![crate::community::SavedCommunity {
            url: "https://friend.example".into(),
            server_id: other_id.into(),
            ..Default::default()
        }];
        // Joining someone else's server never starts a local server.
        assert_eq!(local_restore_expected(&dir, &remote), None);

        // A managed-instance.json for another server not in communities starts nothing.
        let managed = dir.join("managed-instance.json");
        std::fs::write(&managed, serde_json::json!({ "server_id": own_id }).to_string()).unwrap();
        assert_eq!(local_restore_expected(&dir, &remote), None);

        // Matching a saved community restores that server.
        let own = vec![crate::community::SavedCommunity {
            url: "http://127.0.0.1:4580".into(),
            server_id: own_id.into(),
            ..Default::default()
        }];
        assert_eq!(local_restore_expected(&dir, &own), Some(own_id.into()));

        // An explicit AppHost marker restores even before communities lists it.
        let _ = std::fs::remove_file(&managed);
        let plan = crate::local_host::AppHost {
            server_id: own_id.into(),
            mode: "local".into(),
            address: None,
            lan_discovery: false,
            iroh: false,
        };
        plan.save(&dir).unwrap();
        assert_eq!(local_restore_expected(&dir, &[]), Some(own_id.into()));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
